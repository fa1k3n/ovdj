//! The service: the login, the status, and the players (see the crate's documentation).

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use oauth2::basic::BasicClient;
use oauth2::{AuthUrl, AuthorizationCode, ClientId, CsrfToken, PkceCodeChallenge, PkceCodeVerifier, RedirectUrl, Scope, TokenResponse, TokenUrl};
use ovdj_names::{Message, PRODUCT, msg};
use tokio::sync::{mpsc, watch};

#[cfg(feature = "audio")]
use crate::PcmSource;
use crate::login::{self, Saved};
use crate::{
    AUTH, Key, Link, Pcm, REDIRECT, Status, TOKEN, Track, UNPLAYABLE, code_from_redirect, is_client_id, is_demo, sim_tracks, sim_unavailable,
};
#[cfg(feature = "browser")]
use crate::{browser, tap, webapi, widevine};

/// How the server plays Spotify.
#[derive(Clone, Debug)]
pub struct Options {
    /// `--spotify-sim`: a simulation stands in for Spotify (SP-10).
    pub sim: bool,
    /// This is a box, which is lent out (#733): a login belongs to the device that made it, and is gone after a restart unless kept.
    pub lent: bool,
    /// The owner's Spotify app, for the web player.
    pub client_id: Option<String>,
    /// Where the browser finds the server, such as http://127.0.0.1:5271.
    pub page: Option<String>,
    /// Show the player's browser window (`--spotify-window`), for looking into problems.
    pub window: bool,
    /// Why Spotify's player cannot run on this computer ([`no_player`]): Spotify is then `off`, and says this.
    pub no_player: Option<Message>,
    /// What has to be fetched first for the browser here ([`widevine::needed`]).
    #[cfg(feature = "browser")]
    pub module: Option<widevine::Module>,
}

/// Why this computer cannot play Spotify, if it cannot (SP-16): `os` and `arch` as in `std::env::consts`.
pub fn no_player(os: &str, arch: &str) -> Option<Message> {
    match (os, arch) {
        // 32 bits: Google has no Widevine for it, and Firefox neither
        ("linux", "arm") => Some(msg!("spotify.arm")),
        _ => None,
    }
}

impl Options {
    pub fn new(sim: bool) -> Options {
        Options {
            sim,
            lent: false,
            client_id: None,
            page: None,
            window: false,
            no_player: None,
            #[cfg(feature = "browser")]
            module: None,
        }
    }
}

/// The client ID given in Setup or with `--spotify-client-id` (DATA/spotify/app.json).
pub fn saved_client_id(dir: &std::path::Path) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(dir.join("app.json")).ok()?).ok()?;
    v["client_id"].as_str().map(String::from)
}

pub fn save_client_id(dir: &std::path::Path, id: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(dir.join("app.json"), serde_json::json!({ "client_id": id }).to_string())
}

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
    /// On a box, the device that asked.
    device: Option<String>,
}

/// Why a login is not kept on a box.
#[derive(Debug, PartialEq)]
pub enum NotKept {
    /// Only the device that logged in decides, and only while it is logged in.
    NotYours,
    /// It cannot be written, such as on a full card.
    Failed(String),
}

/// On a box: whose login it is (#733).
#[derive(Default)]
struct Loan {
    device: Option<String>,
    /// Which of the device's tokens it was made with ([`Key::token`]): it ends with that one, and not with another.
    token: Option<String>,
    /// It is kept, encrypted with this.
    key: Option<Key>,
    /// It is kept from before the restart, and waits for its device: only that one has the key.
    locked: bool,
}

/// How long between two tries for Spotify, when a login cannot be renewed just now: a box is often up before its network.
#[cfg(feature = "browser")]
const AGAIN: Duration = if cfg!(test) { Duration::from_millis(50) } else { Duration::from_secs(10) };

/// How long the browser may run without the player page before it is started again. The page itself tries again
/// every 2 s; a slow computer needs a while to start the browser.
#[cfg(feature = "browser")]
const PAGE_AWAY: Duration = Duration::from_secs(30);
/// How many times in a row the player's browser is started again (#450), and how long its page is there before that begins anew.
#[cfg(feature = "browser")]
const RESTARTS: u32 = 5;
#[cfg(feature = "browser")]
const RAN_WELL: Duration = Duration::from_secs(60);

/// The player lost Spotify, and its song is silent this long: what it had fetched is used up, and the song is over (#606).
#[cfg(feature = "browser")]
const SILENT: Duration = Duration::from_secs(3);

/// Whether the player has Spotify, for [`Spotify::watch_silence`].
#[cfg(feature = "browser")]
#[derive(Default)]
struct Line {
    lost: bool,
    /// Somebody watches the song already.
    watched: bool,
    /// The song is to be heard: its load is done, and it is not paused.
    sounding: bool,
    /// The song is being loaded, to be heard.
    loading: bool,
    /// The page that had the song is gone: to go on with it, it is loaded again (#869).
    gone: bool,
}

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

pub struct Spotify {
    sim: bool,
    #[cfg_attr(not(feature = "browser"), allow(dead_code))]
    opts: Options,
    dir: PathBuf,
    app: Mutex<Option<String>>,
    loan: Mutex<Loan>,
    /// Counts the logins begun and the log outs: what was begun before the last of them no longer counts.
    turn: AtomicU64,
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
    /// The track held paused, ready to start (OVCP's hot cue): URI and ms.
    cued: Mutex<Option<(String, u64)>>,
    /// The track that plays for nobody yet (#418).
    ready: Mutex<Option<Prepared>>,
    /// Who has the player: the number of the last [`take`](Spotify::take) (0: nobody), and the last number given.
    owner: AtomicU64,
    takes: AtomicU64,
    rt: tokio::runtime::Handle,
    /// The web player's login (SP-11).
    #[cfg(feature = "browser")]
    web: tokio::sync::Mutex<Option<(webapi::Saved, Option<webapi::Token>)>>,
    #[cfg(feature = "browser")]
    http: reqwest::Client,
    /// Where a login is renewed: [`TOKEN`], or a test's own.
    #[cfg(feature = "browser")]
    token_url: String,
    /// The login ([`Spotify::turn`]) that somebody tries to renew, again and again; 0: none.
    #[cfg(feature = "browser")]
    renewing: AtomicU64,
    /// The player pages connected, the newest last: that one has the player. Then their key, and the device once
    /// Spotify knows it. One page is the rule, but the browser can load it again while the first still runs.
    #[cfg(feature = "browser")]
    pages: Mutex<Vec<mpsc::UnboundedSender<String>>>,
    #[cfg(feature = "browser")]
    page_key: String,
    #[cfg(feature = "browser")]
    device: Mutex<Option<String>>,
    #[cfg(feature = "browser")]
    line: Mutex<Line>,
    #[cfg(feature = "browser")]
    running: Mutex<Option<Running>>,
    /// How many times in a row the browser was started again.
    #[cfg(feature = "browser")]
    restarts: std::sync::atomic::AtomicU32,
    /// Starts the browser: [`Spotify::launch`], or a test's own.
    #[cfg(feature = "browser")]
    launcher: fn(&Spotify, &str) -> Result<Running, Message>,
}

/// See [`Spotify::prepare`].
struct Prepared {
    take: u64,
    uri: String,
    since: Instant,
    /// When the player said that it plays it.
    loaded: Option<Instant>,
}

/// What the tap still had of the song before, after a load, is not this one's sound.
const TAIL: Duration = Duration::from_millis(150);
/// A track that plays and is silent this long begins so.
const QUIET: Duration = Duration::from_millis(1500);

impl Spotify {
    /// `dir` keeps the login (SP-04). Must be called inside the server's runtime.
    pub fn new(dir: PathBuf, opts: Options, fails: mpsc::UnboundedSender<Failure>) -> Arc<Spotify> {
        let sim = opts.sim;
        let off = if sim {
            None
        } else if cfg!(feature = "browser") {
            opts.no_player.clone()
        } else {
            Some(msg!("spotify.not_built"))
        };
        #[allow(unused_mut)]
        let (mut state, mut text) = (if off.is_some() { "off" } else { "out" }, off);
        #[cfg(feature = "browser")]
        if state == "out" && !sim && opts.module.as_ref().is_some_and(|m| m.version(&dir).is_none()) {
            (state, text) = ("module", Some(msg!("spotify.module", engine = ovdj_names::ENGINE)));
        }
        let app = opts.client_id.clone();
        let keep = opts.lent.then_some(false);
        let st = Status { state, user: None, text, url: None, redirect: REDIRECT, sim, app: app.clone(), device: None, keep };
        Arc::new(Spotify {
            sim,
            opts,
            dir,
            app: Mutex::new(app),
            loan: Mutex::default(),
            turn: AtomicU64::new(0),
            who: Mutex::new(None),
            status: watch::channel(st).0,
            fails,
            pending: Mutex::new(None),
            catching: std::sync::atomic::AtomicBool::new(false),
            pcm: Pcm::new(),
            playing: Mutex::new(None),
            cued: Mutex::new(None),
            ready: Mutex::new(None),
            owner: AtomicU64::new(0),
            takes: AtomicU64::new(0),
            rt: tokio::runtime::Handle::current(),
            #[cfg(feature = "browser")]
            web: tokio::sync::Mutex::new(None),
            #[cfg(feature = "browser")]
            http: webapi::http(),
            #[cfg(feature = "browser")]
            token_url: TOKEN.into(),
            #[cfg(feature = "browser")]
            renewing: AtomicU64::new(0),
            #[cfg(feature = "browser")]
            pages: Mutex::new(Vec::new()),
            #[cfg(feature = "browser")]
            page_key: CsrfToken::new_random().secret().clone(),
            #[cfg(feature = "browser")]
            device: Mutex::new(None),
            #[cfg(feature = "browser")]
            line: Mutex::default(),
            #[cfg(feature = "browser")]
            running: Mutex::new(None),
            #[cfg(feature = "browser")]
            restarts: std::sync::atomic::AtomicU32::new(0),
            #[cfg(feature = "browser")]
            launcher: Spotify::launch,
        })
    }

    pub fn status(&self) -> Status {
        self.status.borrow().clone()
    }
    pub fn watch(&self) -> watch::Receiver<Status> {
        self.status.subscribe()
    }
    fn set(&self, state: &'static str, user: Option<String>, text: Option<Message>, url: Option<String>) {
        let (device, keep) = self.lent_to();
        let app = self.app.lock().unwrap().clone();
        let s = Status { state, user, text, url, redirect: REDIRECT, sim: self.sim, app, device, keep };
        self.status.send_if_modified(|old| {
            let changed = *old != s;
            *old = s;
            changed
        });
    }

    /// The status is as it was, but for the app, the device and whether the login is kept.
    fn tell(&self) {
        let (device, keep) = self.lent_to();
        let app = self.app.lock().unwrap().clone();
        self.status.send_if_modified(|s| {
            let changed = (&s.app, &s.device, s.keep) != (&app, &device, keep);
            (s.app, s.device, s.keep) = (app, device, keep);
            changed
        });
    }

    fn lent_to(&self) -> (Option<String>, Option<bool>) {
        let l = self.loan.lock().unwrap();
        (l.device.clone(), self.opts.lent.then_some(l.key.is_some() || l.locked))
    }

    /// The login goes where this computer keeps it: on a box only when it is to be kept, and then encrypted.
    fn store(&self, saved: &Saved) -> std::io::Result<()> {
        if !self.opts.lent {
            return login::save(&self.dir, saved);
        }
        let l = self.loan.lock().unwrap();
        match (&l.device, &l.key) {
            (Some(d), Some(k)) => login::seal(&self.dir, d, k, saved),
            _ => Ok(()),
        }
    }

    /// What Spotify left in the player's browser goes too, on a box. Its processes may take a moment to end.
    fn wipe(self: &Arc<Self>) {
        let profile = self.dir.join("player-profile");
        let (mine, me) = (self.turn.load(Ordering::SeqCst), Arc::downgrade(self));
        let gone = move || std::fs::remove_dir_all(&profile).is_ok() || !profile.exists();
        if !self.opts.lent || gone() {
            return;
        }
        self.rt.spawn(async move {
            for _ in 0..20 {
                tokio::time::sleep(Duration::from_millis(250)).await;
                // a new login's player has it now, and began by deleting it
                if me.upgrade().is_none_or(|s| s.turn.load(Ordering::SeqCst) != mine) || gone() {
                    return;
                }
            }
            tracing::warn!("spotify: the player's browser profile could not be deleted");
        });
    }

    /// Use the login kept from last time, if there is one. On a box it waits for its device ([`Spotify::here`]).
    pub fn start(self: &Arc<Self>) {
        if self.opts.lent {
            // one from before a box forgot them
            let _ = std::fs::remove_file(self.dir.join("web-login.json"));
            let (device, token) = login::sealed_for(&self.dir).unzip();
            if device.is_none() {
                login::forget(&self.dir);
                self.wipe();
            }
            let text = device.as_ref().map(|d| msg!("spotify.kept", device = d.clone()));
            *self.loan.lock().unwrap() = Loan { locked: device.is_some(), device, token, key: None };
            match self.status().state {
                "out" => self.set("out", None, text, None),
                _ => self.tell(),
            }
        }
        #[cfg(feature = "browser")]
        if !self.sim && self.opts.no_player.is_none() && !self.lacks_module() {
            if let Some(m) = self.opts.module.clone().filter(|m| m.old(&self.dir)) {
                // the player takes a newer one at its next start
                let (http, dir) = (self.http.clone(), self.dir.clone());
                self.rt.spawn(async move {
                    match m.fetch(&http, &dir).await {
                        Ok(v) => tracing::info!("spotify: Widevine {v}"),
                        Err(e) => tracing::warn!("spotify: {e}"),
                    }
                });
            }
            if let Some(saved) = login::load(&self.dir).filter(|_| !self.opts.lent) {
                if self.app.lock().unwrap().as_deref().is_some_and(|c| c != saved.client_id) {
                    tracing::info!("spotify: the kept login is for another Spotify app; log in again");
                    return;
                }
                self.use_kept(saved);
            }
        }
    }

    #[cfg(feature = "browser")]
    fn use_kept(self: &Arc<Self>, saved: Saved) {
        let (me, turn) = (self.clone(), self.next_turn());
        self.set("connecting", saved.user.clone(), None, None);
        self.rt.spawn(async move { me.web_login(turn, saved, None).await });
    }

    fn next_turn(&self) -> u64 {
        self.turn.fetch_add(1, Ordering::SeqCst) + 1
    }

    /// On a box: `device` is connected, and `key` is made from its token. A login of its that was kept is used again. One that was kept with
    /// another of its tokens, for another kind of network, goes on waiting for that.
    pub fn here(self: &Arc<Self>, device: &str, key: Key) {
        {
            let mut l = self.loan.lock().unwrap();
            if !l.locked || l.device.as_deref() != Some(device) || self.status().state != "out" {
                return;
            }
            if l.token.as_ref() != Some(&key.token) {
                drop(l);
                let why = msg!("spotify.kept_elsewhere", device = device);
                if self.status().text.as_ref() != Some(&why) {
                    self.set("out", None, Some(why), None);
                }
                return;
            }
            l.locked = false;
            l.key = Some(key.clone());
        }
        let app = self.app.lock().unwrap().clone();
        match login::unseal(&self.dir, &key).filter(|s| self.sim || app.as_ref() == Some(&s.client_id)) {
            Some(saved) if self.sim => self.set("ready", saved.user, None, None),
            #[cfg(feature = "browser")]
            Some(saved) => self.use_kept(saved),
            _ => {
                tracing::warn!("spotify: the kept login cannot be used any more; log in again");
                self.logout(None);
            }
        }
    }

    /// On a box: a device is forgotten, or paired anew under its name, and has only `tokens` left. A login made with another goes with it.
    pub fn device_gone(self: &Arc<Self>, device: &str, tokens: &[String]) {
        let gone = {
            let l = self.loan.lock().unwrap();
            l.device.as_deref() == Some(device) && l.token.as_ref().is_none_or(|t| !tokens.contains(t))
        };
        if gone {
            self.logout(Some(msg!("spotify.left_forgotten", device = device)));
        }
    }

    /// On a box: keep the login over a restart, encrypted with the key of `device`, or no longer. Only for the device that logged in.
    pub async fn keep(self: &Arc<Self>, device: Option<(&str, &Key)>, on: bool) -> Result<(), NotKept> {
        let mine = |l: &Loan| l.device.is_some() && l.device.as_deref() == device.map(|d| d.0);
        let (yours, locked) = {
            let l = self.loan.lock().unwrap();
            (mine(&l), l.locked)
        };
        let Some((_, key)) = device.filter(|_| yours) else { return Err(NotKept::NotYours) };
        if !on {
            if locked {
                self.logout(None);
            } else {
                self.loan.lock().unwrap().key = None;
                login::forget(&self.dir);
                self.tell();
            }
            return Ok(());
        }
        // it is kept already, and waits
        if locked {
            return Ok(());
        }
        // held until the file is written, so that a log out in between deletes it
        #[cfg(feature = "browser")]
        let web = self.web.lock().await;
        #[cfg(feature = "browser")]
        let saved = web.as_ref().map(|(s, _)| s.clone());
        #[cfg(not(feature = "browser"))]
        let saved = None;
        let made_up = || Saved { client_id: "simulated".into(), refresh: "simulated".into(), user: self.status().user };
        let saved = if self.sim { (self.status().state == "ready").then(made_up) } else { saved };
        let Some(saved) = saved else { return Err(NotKept::NotYours) };
        let before = {
            let mut l = self.loan.lock().unwrap();
            if !mine(&l) {
                return Err(NotKept::NotYours);
            }
            (l.key.replace(key.clone()), l.token.replace(key.token.clone()))
        };
        if let Err(e) = self.store(&saved) {
            let mut l = self.loan.lock().unwrap();
            // one that was kept before still is: a file that cannot be written leaves the old one
            (l.key, l.token) = before;
            return Err(NotKept::Failed(e.to_string()));
        }
        self.tell();
        Ok(())
    }

    /// Another Spotify app: whoever is logged in with the one before is logged out (SP-12).
    pub fn set_app(self: &Arc<Self>, id: &str) -> Result<(), String> {
        if !is_client_id(id) {
            return Err("that is not a Client ID".into());
        }
        if self.app.lock().unwrap().as_deref() == Some(id) {
            return Ok(());
        }
        save_client_id(&self.dir, id).map_err(|e| format!("cannot keep the Client ID: {e}"))?;
        *self.app.lock().unwrap() = Some(id.to_string());
        self.logout(None);
        self.tell();
        Ok(())
    }

    /// The browser here needs Widevine, and it has not been fetched (SP-18).
    #[cfg(feature = "browser")]
    fn lacks_module(&self) -> bool {
        self.opts.module.as_ref().is_some_and(|m| m.version(&self.dir).is_none())
    }

    /// Fetch Widevine from Google, as somebody asked for it; the status says how it goes. Then a login kept from before is used.
    pub fn fetch_module(self: &Arc<Self>) -> Result<(), String> {
        #[cfg(feature = "browser")]
        if let Some(m) = self.opts.module.clone().filter(|_| !self.sim && self.opts.no_player.is_none()) {
            let mut begun = false;
            self.status.send_if_modified(|s| {
                begun = s.state == "module";
                if begun {
                    (s.state, s.text) = ("fetching", None);
                }
                begun
            });
            if begun {
                let me = self.clone();
                self.rt.spawn(async move {
                    match m.fetch(&me.http, &me.dir).await {
                        Ok(v) => {
                            tracing::info!("spotify: Widevine {v} is here");
                            me.set("out", None, None, None);
                            me.start();
                        }
                        Err(why) => {
                            tracing::warn!("spotify: {why}");
                            me.set("module", None, Some(why), None);
                        }
                    }
                });
            }
            return Ok(());
        }
        Err("nothing has to be fetched for Spotify on this computer".into())
    }

    /// Begin a login: returns Spotify's sign-in page, and catches the browser on 127.0.0.1:8898 if it is on this machine (SP-03).
    /// On a box it is `device`'s, and whoever was logged in is logged out.
    pub fn login(self: &Arc<Self>, device: Option<(&str, &Key)>) -> Result<String, String> {
        let st = self.status();
        if ["off", "module", "fetching"].contains(&st.state) {
            return Err(st
                .text
                .unwrap_or_else(|| if st.state == "off" { msg!("spotify.not_built") } else { msg!("spotify.module", engine = ovdj_names::ENGINE) })
                .to_string());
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
        let (device, token) = device.filter(|_| self.opts.lent).map(|(d, k)| (d.to_string(), k.token.clone())).unzip();
        if self.opts.lent && self.status().state != "login" {
            self.logout(None);
        }
        if self.opts.lent {
            *self.loan.lock().unwrap() = Loan { device: device.clone(), token, key: None, locked: false };
        }
        *self.pending.lock().unwrap() = Some(Pending { csrf: csrf.secret().clone(), verifier: verifier.secret().clone(), client_id, device });
        self.set("login", None, None, Some(url.to_string()));
        // nobody has a browser on a box, and there the code comes from the device
        if !self.opts.lent && !self.catching.swap(true, Ordering::SeqCst) {
            let me = self.clone();
            self.rt.spawn(async move {
                me.clone().catch_redirect().await;
                me.catching.store(false, Ordering::SeqCst);
            });
        }
        Ok(url.to_string())
    }

    /// Finish a login with where the browser ended up. On a box only `device`, which began it, can.
    pub fn code(self: &Arc<Self>, pasted: &str, device: Option<&str>) -> Result<(), String> {
        let (code, state) = code_from_redirect(pasted)?;
        let p = {
            let mut pending = self.pending.lock().unwrap();
            match pending.as_ref() {
                None => return Err("Press Log in first".into()),
                Some(p) if self.opts.lent && (p.device.is_none() || p.device.as_deref() != device) => {
                    return Err("Another device began this login. Press Log in here.".into());
                }
                Some(p) if p.csrf != state => return Err("That address is from an older login. Press Log in again.".into()),
                _ => pending.take().expect("pending"),
            }
        };
        if self.sim {
            self.set("ready", Some("Test User".into()), None, None);
            return Ok(());
        }
        self.set("connecting", None, None, None);
        let (me, turn) = (self.clone(), self.next_turn());
        self.rt.spawn(async move {
            let client = BasicClient::new(ClientId::new(p.client_id.clone()))
                .set_auth_uri(AuthUrl::new(AUTH.into()).expect("auth url"))
                .set_token_uri(TokenUrl::new(TOKEN.into()).expect("token url"))
                .set_redirect_uri(RedirectUrl::new(REDIRECT.into()).expect("redirect url"));
            let http = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().expect("http client");
            let token =
                client.exchange_code(AuthorizationCode::new(code)).set_pkce_verifier(PkceCodeVerifier::new(p.verifier)).request_async(&http).await;
            match token {
                Ok(t) => me.logged_in(turn, p.client_id, t).await,
                Err(_) if me.turn.load(Ordering::SeqCst) != turn => {}
                Err(e) => {
                    tracing::warn!("spotify: the login failed: {e}");
                    me.no_login(msg!("spotify.not_accepted"));
                }
            }
        });
        Ok(())
    }

    /// A login came to nothing: on a box no device has one.
    fn no_login(&self, why: Message) {
        *self.loan.lock().unwrap() = Loan::default();
        self.set("error", None, Some(why), None);
    }

    /// The app to log in with, and what to ask for.
    fn app(&self) -> Result<(String, &'static [&'static str]), String> {
        if self.sim {
            return Ok(("simulated".into(), &["streaming"]));
        }
        #[cfg(feature = "browser")]
        if let Some(id) = &*self.app.lock().unwrap() {
            return Ok((id.clone(), webapi::SCOPES));
        }
        Err(format!(
            "{PRODUCT} needs your own Spotify app to play Spotify. Create one at developer.spotify.com, add the redirect URI http://127.0.0.1:8898/login, and give its Client ID in Setup > Spotify."
        ))
    }

    async fn logged_in(self: Arc<Self>, turn: u64, client_id: String, t: oauth2::basic::BasicTokenResponse) {
        let access = t.access_token().secret().clone();
        #[cfg(feature = "browser")]
        {
            let Some(refresh) = t.refresh_token().map(|r| r.secret().clone()) else {
                self.no_login(msg!("spotify.no_lasting_login"));
                return;
            };
            let until = std::time::Instant::now() + t.expires_in().unwrap_or(Duration::from_secs(3600));
            let saved = Saved { client_id, refresh, user: None };
            let given = t.scopes().map(|s| s.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" "));
            let playlists = webapi::reads_playlists(given.as_deref());
            self.web_login(turn, saved, Some(webapi::Token { access, until, playlists })).await;
        }
        #[cfg(not(feature = "browser"))]
        let _ = (turn, client_id, access);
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
            let text = match self.code(&path, None) {
                Ok(()) => format!("You are logged in to Spotify. You can close this page and go back to {PRODUCT}."),
                Err(e) => e,
            };
            let body = format!(
                "<!doctype html><meta charset=utf-8><title>{PRODUCT}</title><body style=\"font:18px sans-serif;margin:3em\"><p>{}</p>",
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

    /// Forget the login, and say `why` when nobody asked for it here. A song of Spotify's that plays fails, so that its lane goes on.
    pub fn logout(self: &Arc<Self>, why: Option<Message>) {
        let turn = self.next_turn();
        *self.pending.lock().unwrap() = None;
        *self.loan.lock().unwrap() = Loan::default();
        *self.cued.lock().unwrap() = None;
        let playing = self.playing.lock().unwrap().clone();
        if let Some(uri) = playing.filter(|u| !is_demo(u)) {
            self.fail(&uri, "ends: Spotify was logged out");
        }
        self.stop();
        *self.who.lock().unwrap() = None;
        login::forget(&self.dir);
        let _ = std::fs::remove_file(self.dir.join("credentials.json"));
        #[cfg(feature = "browser")]
        {
            self.stop_player();
            match self.web.try_lock() {
                Ok(mut w) => *w = None,
                // it is being renewed: whoever does that may keep it once more after this
                Err(_) => {
                    let me = Arc::downgrade(self);
                    self.rt.spawn(async move {
                        let Some(me) = me.upgrade() else { return };
                        let mut w = me.web.lock().await;
                        if me.turn.load(Ordering::SeqCst) == turn {
                            *w = None;
                            login::forget(&me.dir);
                        }
                    });
                }
            }
        }
        let _ = turn;
        self.wipe();
        if ["module", "fetching", "off"].contains(&self.status().state) {
            return self.tell();
        }
        self.set("out", None, why, None);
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
            return match crate::sim_refused(link) {
                Some(why) => Err(why.into()),
                None => Ok(sim_tracks(link)),
            };
        }
        #[cfg(feature = "browser")]
        {
            let token = self.access().await?;
            let found = webapi::lookup(&self.http, &token, link).await;
            let old = || async { self.web.lock().await.as_ref().and_then(|(_, t)| t.as_ref()).is_some_and(|t| !t.playlists) };
            match found {
                Err(e) if e == crate::NOT_YOURS && old().await => Err(crate::ASK_AGAIN.into()),
                f => f,
            }
        }
        #[cfg(not(feature = "browser"))]
        Err(msg!("spotify.not_built").to_string())
    }

    /// The tracks a file may be, the likeliest first (#176); none when Spotify has nothing like it.
    pub async fn find(&self, want: &crate::Wanted) -> Result<Vec<crate::Found>, String> {
        if self.sim {
            return if self.status().state == "ready" { Ok(crate::sim_find(want)) } else { Err("Log in to Spotify first".into()) };
        }
        #[cfg(feature = "browser")]
        {
            let token = self.access().await?;
            webapi::find(&self.http, &token, want).await
        }
        #[cfg(not(feature = "browser"))]
        Err(msg!("spotify.not_built").to_string())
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
        {
            let ms = (start.max(0.0) * 1000.0) as u32;
            if !self.to_page(&browser::ToPage::Load { uri: uri.to_string(), ms, play: true }) {
                self.fail(uri, self.no_page());
                return None;
            }
            Some(PcmSource::new(self.pcm.clone()))
        }
        #[cfg(not(feature = "browser"))]
        {
            let _ = start;
            self.fail(uri, "cannot play: Engine is built without Spotify");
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
            self.fail(uri, "cannot play: Engine is built without Spotify");
        } else if sim_unavailable(uri) {
            self.fail(uri, UNPLAYABLE);
        }
        None
    }

    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    pub fn pause(&self) {
        #[cfg(feature = "browser")]
        self.to_page(&browser::ToPage::Pause);
    }
    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    pub fn resume(&self) {
        #[cfg(feature = "browser")]
        {
            self.pcm.clear();
            self.to_page(&browser::ToPage::Resume);
        }
    }
    pub fn stop(&self) {
        let was = self.playing.lock().unwrap().take();
        #[cfg(feature = "browser")]
        if was.is_some() {
            self.to_page(&browser::ToPage::Pause);
        }
        let _ = was;
        self.pcm.clear();
    }

    /// The samples the player sends, for the output to read ([`PcmSource`](crate::PcmSource) with `audio`).
    pub fn pcm(&self) -> Arc<Pcm> {
        self.pcm.clone()
    }

    /// OVCP's hot cue: hold `uri` paused at `ms` in the player, so that [`take`](Spotify::take) of the same starts
    /// it in a few ms (a load takes 150–550 ms). Whoever had the player loses it. False when nothing can play.
    pub fn cue(&self, uri: &str, ms: u64) -> bool {
        if is_demo(uri) || self.sim {
            *self.cued.lock().unwrap() = Some((uri.to_string(), ms));
            self.owner.store(0, Ordering::SeqCst);
            return true;
        }
        #[cfg(feature = "browser")]
        {
            let ok = self.to_page(&browser::ToPage::Load { uri: uri.to_string(), ms: ms.min(u32::MAX as u64) as u32, play: false });
            if ok {
                *self.cued.lock().unwrap() = Some((uri.to_string(), ms));
                *self.playing.lock().unwrap() = None;
                self.owner.store(0, Ordering::SeqCst);
            }
            ok
        }
        #[cfg(not(feature = "browser"))]
        false
    }

    /// The cue held ready, if any.
    pub fn cued(&self) -> Option<(String, u64)> {
        self.cued.lock().unwrap().clone()
    }

    /// Take the player for `uri` from `ms` (OVCP: one lane at a time): the cue starts when it is the same track at
    /// the same point, else the track loads. Gives the number that [`pause_take`](Spotify::pause_take),
    /// [`resume_take`](Spotify::resume_take) and [`stop_take`](Spotify::stop_take) want; a later take wins.
    /// The error is words for the operator, after the track's name. A track that fails later comes as a [`Failure`].
    pub fn take(&self, uri: &str, ms: u64) -> Result<u64, String> {
        if let Some(p) = self.ready.lock().unwrap().take() {
            if p.uri == uri && self.has(p.take) {
                return Ok(p.take); // it sounds already
            }
        }
        self.start_take(uri, ms).map(|(n, _)| n)
    }

    /// Let the player play `uri` before anyone hears it (#418): the next [`take`](Spotify::take) of it goes on with it.
    pub fn prepare(&self, uri: &str, ms: u64) -> Result<(), String> {
        let (take, cued) = self.start_take(uri, ms)?;
        let now = Instant::now();
        let there = if self.sim { !crate::sim_never(uri) } else { cued };
        *self.ready.lock().unwrap() = Some(Prepared { take, uri: uri.to_string(), since: now, loaded: there.then_some(now) });
        Ok(())
    }

    /// It sounds. `over`: another track of Spotify is heard until the player goes over, so its sound says nothing.
    pub fn prepared(&self, over: bool) -> bool {
        let ready = self.ready.lock().unwrap();
        let Some(p) = ready.as_ref() else { return false };
        let sound = || self.pcm.sounds() && (p.loaded.is_some() || p.since.elapsed() >= TAIL);
        p.loaded.is_some_and(|t| over || self.sim || is_demo(&p.uri) || t.elapsed() >= QUIET) || !over && sound()
    }

    /// It is not wanted after all.
    pub fn unprepare(&self) {
        let p = self.ready.lock().unwrap().take();
        if let Some(p) = p {
            self.stop_take(p.take);
        }
    }

    /// The take's number, and whether the track was held ready.
    fn start_take(&self, uri: &str, ms: u64) -> Result<(u64, bool), String> {
        *self.ready.lock().unwrap() = None;
        let n = self.takes.fetch_add(1, Ordering::SeqCst) + 1;
        let cued = self.cued.lock().unwrap().take().is_some_and(|(u, m)| u == uri && m == ms);
        self.pcm.clear();
        if !is_demo(uri) {
            if self.sim {
                if sim_unavailable(uri) {
                    return Err(UNPLAYABLE.into());
                }
            } else {
                self.load(uri, ms, cued)?;
            }
        }
        *self.playing.lock().unwrap() = Some(uri.to_string());
        self.owner.store(n, Ordering::SeqCst);
        Ok((n, cued))
    }

    #[cfg(feature = "browser")]
    fn load(&self, uri: &str, ms: u64, cued: bool) -> Result<(), String> {
        let m = if cued {
            browser::ToPage::Resume
        } else {
            browser::ToPage::Load { uri: uri.to_string(), ms: ms.min(u32::MAX as u64) as u32, play: true }
        };
        if !self.to_page(&m) {
            return Err(self.no_page().into());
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
    /// which gives a new take. When that fails it is a [`Failure`] too.
    pub fn resume_take(&self, n: u64, uri: &str, ms: u64) -> Result<u64, String> {
        #[cfg(feature = "browser")]
        let gone = !is_demo(uri) && self.line.lock().unwrap().gone;
        #[cfg(not(feature = "browser"))]
        let gone = false;
        if gone || !self.has(n) {
            return self.take(uri, ms).inspect_err(|why| {
                // the lane plays already, and waits for nothing more: it has to hear that nothing comes
                self.stop_take(n);
                let _ = self.fails.send(Failure { path: uri.to_string(), text: why.clone() });
            });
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
    /// Use a login (new, or kept from last time), then start the player. Not when it was logged out since, or another begun: `turn`.
    async fn web_login(self: Arc<Self>, turn: u64, mut saved: Saved, mut token: Option<webapi::Token>) {
        let over = || self.turn.load(Ordering::SeqCst) != turn;
        let token = loop {
            if let Some(t) = token.take() {
                break t;
            }
            match webapi::refresh(&self.http, &self.token_url, &mut saved).await {
                Ok(t) => token = Some(t),
                Err(_) if over() => return,
                Err(e) => {
                    tracing::warn!("spotify: {e}");
                    if !e.starts_with(webapi::AWAY) {
                        return self.lost(saved.user.clone(), e);
                    }
                    self.set("connecting", saved.user.clone(), Some(e.into()), None);
                    tokio::time::sleep(AGAIN).await;
                    if over() {
                        return;
                    }
                }
            }
        };
        if let Some(u) = webapi::user(&self.http, &token.access).await {
            saved.user = Some(u);
        }
        let mut web = self.web.lock().await;
        if over() {
            return;
        }
        if let Err(e) = self.store(&saved) {
            tracing::warn!("spotify: cannot keep the login: {e}");
        }
        // a box's log outlives the login
        let user = saved.user.as_deref().filter(|_| !self.opts.lent);
        tracing::info!("spotify: logged in{}", user.map(|u| format!(" as {u}")).unwrap_or_default());
        *self.who.lock().unwrap() = saved.user.clone();
        *web = Some((saved, Some(token)));
        drop(web);
        self.set("connecting", self.who(), Some(msg!("spotify.starting")), None);
        self.restarts.store(0, Ordering::SeqCst);
        self.end_player();
        self.start_player();
    }

    /// A new login while the player runs: it has the old one's token, and does not register again by itself (#872). Its song ends, as at
    /// a log out.
    fn end_player(&self) {
        if self.running.lock().unwrap().is_none() {
            return;
        }
        *self.cued.lock().unwrap() = None;
        *self.ready.lock().unwrap() = None;
        let playing = self.playing.lock().unwrap().clone();
        if let Some(uri) = playing.filter(|u| !is_demo(u)) {
            self.fail(&uri, "ends: Spotify was logged in anew");
        }
        self.stop_player();
        self.pcm.clear();
    }

    /// The login does not work any more. On a box it is gone then, and so is what was kept of it.
    fn lost(self: &Arc<Self>, user: Option<String>, why: String) {
        if self.opts.lent && why == webapi::EXPIRED {
            self.logout(Some(why.into()));
        } else {
            self.set("error", user, Some(why.into()), None);
        }
    }

    fn who(&self) -> Option<String> {
        self.who.lock().unwrap().clone()
    }

    /// Why there is no player page to play a track.
    fn no_page(&self) -> &'static str {
        if self.opts.no_player.is_some() {
            "cannot play: the computer that runs Engine cannot play Spotify"
        } else if self.who().is_none() {
            "cannot play: Spotify is not logged in"
        } else {
            "cannot play: the Spotify player is not running yet"
        }
    }

    /// A fresh access token, renewed when it is about to run out.
    async fn access(&self) -> Result<String, String> {
        let mut w = self.web.lock().await;
        let Some((saved, token)) = w.as_mut() else { return Err(self.opts.no_player.as_deref().unwrap_or("Log in to Spotify first").into()) };
        if let Some(t) = token.as_ref().filter(|t| t.fresh()) {
            return Ok(t.access.clone());
        }
        let turn = self.turn.load(Ordering::SeqCst);
        let t = webapi::refresh(&self.http, &self.token_url, saved).await?;
        if self.who.lock().unwrap().is_none() && self.turn.load(Ordering::SeqCst) != turn {
            return Err("Log in to Spotify first".into()); // logged out meanwhile
        }
        let _ = self.store(saved);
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
        let Some(base) = self.opts.page.as_deref() else {
            tracing::warn!("spotify: no address for the player page");
            return;
        };
        let r = match (self.launcher)(self, base) {
            Ok(r) => r,
            Err(why) => {
                tracing::warn!("spotify: {why}");
                drop(run);
                self.set("error", self.who(), Some(why), None);
                return;
            }
        };
        let pid = r.child.id();
        *run = Some(r);
        drop(run);
        let me = self.clone();
        self.rt.spawn(async move { me.watch_player(pid).await });
    }

    /// The browser with the player page, and the tap it plays into.
    fn launch(&self, base: &str) -> Result<Running, Message> {
        let kind = browser::Kind::of(std::env::consts::OS, self.opts.module.is_some());
        let bin = browser::find(kind).ok_or_else(|| match kind {
            browser::Kind::Firefox => msg!("spotify.needs_firefox", product = PRODUCT),
            browser::Kind::Chromium if cfg!(windows) => msg!("spotify.needs_edge", product = PRODUCT),
            browser::Kind::Chromium => msg!("spotify.needs_chromium", product = PRODUCT),
        })?;
        let tap = tap::open(self.pcm.clone(), &self.dir).map_err(|e| msg!("spotify.no_sound", why = e))?;
        let profile = self.dir.join("player-profile");
        if self.opts.lent {
            let _ = std::fs::remove_dir_all(&profile);
        }
        let started = browser::prepare(kind, &profile, self.opts.module.is_some().then(|| widevine::folder(&self.dir)).as_deref())
            .map_err(|e| msg!("spotify.no_profile", why = e.to_string()))
            .and_then(|_| {
                // on Windows the page has its sound open all the time: the browser is turned down before a song plays
                let hold = if cfg!(windows) { "&hold=1" } else { "" };
                let url = format!("{base}/spotify/player?key={}{hold}", self.page_key);
                let run = browser::spawn(kind, &bin, &profile, &url, self.opts.window, &tap.browser_env());
                run.map_err(|e| msg!("spotify.no_start", program = bin.display().to_string(), why = e.to_string()))
            });
        match started {
            Ok(child) => {
                tap.watch_pid(child.id());
                let window = if self.opts.window { "" } else { ", no window" };
                tracing::info!("spotify: started the player in {} (pid {}{window})", bin.display(), child.id());
                Ok(Running { child, tap })
            }
            Err(why) => {
                tap.close();
                Err(why)
            }
        }
    }

    /// Start the browser `pid` again when it stops while logged in, or when it runs on but its page has been away for
    /// [`PAGE_AWAY`] (the tab can crash alone). At most [`RESTARTS`] times in a row: one that ran well for a while begins anew.
    async fn watch_player(self: Arc<Self>, pid: u32) {
        let mut there = tokio::time::Instant::now();
        // since when its page is there without a break
        let mut since = None;
        loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let exited = {
                let mut run = self.running.lock().unwrap();
                match run.as_mut() {
                    None => return,                           // logged out or shut down
                    Some(r) if r.child.id() != pid => return, // another one was started since
                    Some(r) => matches!(r.child.try_wait(), Ok(Some(_))),
                }
            };
            if !self.pages.lock().unwrap().is_empty() {
                there = tokio::time::Instant::now();
                if since.get_or_insert(there).elapsed() >= RAN_WELL {
                    self.restarts.store(0, Ordering::SeqCst);
                }
            } else {
                since = None;
            }
            if !exited && there.elapsed() < PAGE_AWAY {
                continue;
            }
            if let Some(r) = self.running.lock().unwrap().take() {
                r.end();
            }
            *self.device.lock().unwrap() = None;
            if self.restarts.fetch_add(1, Ordering::SeqCst) >= RESTARTS {
                tracing::warn!("spotify: the player's browser keeps stopping; it is not started again");
                self.set("error", self.who(), Some(msg!("spotify.keeps_stopping")), None);
                return;
            }
            let why = if exited { "stopped" } else { "runs, but its page is gone" };
            tracing::warn!("spotify: the player's browser {why}; starting it again");
            self.set("connecting", self.who(), Some(msg!("spotify.starting_again")), None);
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
        let mut line = self.line.lock().unwrap();
        (line.lost, line.sounding, line.loading, line.gone) = (false, false, false, true);
    }

    /// Send to the player page; false when it is not connected.
    fn to_page(&self, m: &browser::ToPage) -> bool {
        // held while it is sent, as the page may answer at once
        let mut line = self.line.lock().unwrap();
        let pages = self.pages.lock().unwrap();
        let sent = pages.last().is_some_and(|tx| tx.send(serde_json::to_string(m).expect("json")).is_ok());
        match m {
            browser::ToPage::Resume => line.sounding = true,
            // one that reaches no page changes nothing of what the last one had
            browser::ToPage::Load { play, .. } if sent => (line.sounding, line.loading, line.gone) = (false, *play, false),
            browser::ToPage::Pause => (line.sounding, line.loading) = (false, false),
            _ => {}
        }
        sent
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
    pub fn page_gone(self: &Arc<Self>, tx: &mpsc::UnboundedSender<String>) {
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
            {
                // So did the song that plays. It is not over at once: the page may only have lost us, and play on. Silent, it fails.
                let mut line = self.line.lock().unwrap();
                line.sounding |= std::mem::take(&mut line.loading);
                line.gone = true;
                // an older page that is left does not say again that it is ready
                line.lost |= left == 0;
                self.watch_line(&mut line);
            }
            if left == 0 {
                *self.device.lock().unwrap() = None;
                if self.running.lock().unwrap().is_some() {
                    self.set("connecting", self.who(), Some(msg!("spotify.waiting")), None);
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
                self.line.lock().unwrap().lost = false;
                self.set("ready", self.who(), None, None);
            }
            P::NotReady => {
                self.set("connecting", self.who(), Some(msg!("spotify.connection_lost")), None);
                let mut line = self.line.lock().unwrap();
                line.lost = true;
                self.watch_line(&mut line);
            }
            P::Token => match self.access().await {
                Ok(token) => {
                    self.to_page(&browser::ToPage::Token { token });
                }
                Err(e) => {
                    tracing::warn!("spotify: {e}");
                    if self.who().is_some() {
                        self.not_renewed(e);
                    }
                }
            },
            P::Loaded { uri, took } => {
                tracing::info!("spotify: {uri} plays after {took} ms");
                if self.playing.lock().unwrap().as_ref() == Some(&uri) {
                    let mut line = self.line.lock().unwrap();
                    (line.sounding, line.loading) = (true, false);
                }
                if let Some(p) = self.ready.lock().unwrap().as_mut().filter(|p| p.uri == uri) {
                    p.loaded.get_or_insert_with(Instant::now);
                }
            }
            P::Log { text } => tracing::info!("spotify player: {text}"),
            P::Error { kind, message, uri } => {
                tracing::warn!("spotify player: {kind}: {message}");
                match kind.as_str() {
                    "init" => self.set("error", self.who(), Some(msg!("spotify.browser", why = message)), None),
                    "account" => self.set("error", self.who(), Some(msg!("spotify.account")), None),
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

    /// The login could not be renewed for the page, which waits for its token. What passes is tried again until it goes (#871).
    fn not_renewed(self: &Arc<Self>, why: String) {
        if !why.starts_with(webapi::AWAY) {
            return self.lost(self.who(), why);
        }
        // what the player says is wrong is so still, whatever becomes of the token
        if self.status().state != "error" {
            self.set("connecting", self.who(), Some(why.into()), None);
        }
        let (me, turn) = (self.clone(), self.turn.load(Ordering::SeqCst));
        if self.renewing.swap(turn, Ordering::SeqCst) == turn {
            return;
        }
        self.rt.spawn(async move {
            let r = loop {
                tokio::time::sleep(AGAIN).await;
                if me.turn.load(Ordering::SeqCst) != turn {
                    break None; // logged out, or another login
                }
                match me.access().await {
                    Err(e) if e.starts_with(webapi::AWAY) => {}
                    r => break Some(r),
                }
            };
            let _ = me.renewing.compare_exchange(turn, 0, Ordering::SeqCst, Ordering::SeqCst);
            match r.filter(|_| me.turn.load(Ordering::SeqCst) == turn) {
                Some(Ok(token)) => {
                    tracing::info!("spotify: the login is renewed");
                    me.to_page(&browser::ToPage::Token { token });
                    let st = me.status();
                    if st.state == "connecting" && st.text.is_some_and(|t| t.starts_with(webapi::AWAY)) {
                        // a player that is registered says so only once
                        let (there, lost) = (me.device.lock().unwrap().is_some(), me.line.lock().unwrap().lost);
                        match (there, lost) {
                            (true, false) => me.set("ready", me.who(), None, None),
                            (true, true) => me.set("connecting", me.who(), Some(msg!("spotify.connection_lost")), None),
                            _ => me.set("connecting", me.who(), Some(msg!("spotify.starting")), None),
                        }
                    }
                }
                Some(Err(e)) => me.lost(me.who(), e),
                None => {}
            }
        });
    }

    /// Somebody watches the song that plays, see [`Spotify::watch_silence`].
    fn watch_line(self: &Arc<Self>, line: &mut Line) {
        if !std::mem::replace(&mut line.watched, true) {
            self.rt.spawn(self.clone().watch_silence());
        }
    }

    /// While Spotify is lost, or the page with the song has gone: the player plays what it has fetched, and then nothing, without a word. A song that is silent for
    /// [`SILENT`] fails. The song that played as Spotify went is watched until it is heard with Spotify back: it may stay silent then too.
    async fn watch_silence(self: Arc<Self>) {
        let mut song = self.owner.load(Ordering::SeqCst);
        let (mut heard, mut since) = (self.pcm.heard(), tokio::time::Instant::now());
        loop {
            tokio::time::sleep(Duration::from_millis(250)).await;
            let (owner, now) = (self.owner.load(Ordering::SeqCst), self.pcm.heard());
            let sounds = now != heard;
            {
                let mut line = self.line.lock().unwrap();
                if !line.lost && (owner != song || !line.sounding || sounds) {
                    line.watched = false;
                    return;
                }
                if owner != song || !line.sounding || sounds {
                    (song, heard, since) = (owner, now, tokio::time::Instant::now());
                    continue;
                }
            }
            if since.elapsed() >= SILENT {
                let playing = self.playing.lock().unwrap().clone();
                if let Some(uri) = playing {
                    tracing::warn!("spotify: {uri} is silent, and Spotify is lost");
                    self.fail(&uri, "is silent: the player lost its connection to Spotify");
                }
                self.line.lock().unwrap().sounding = false;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_link;

    const ID: &str = "4uLU6hMCjMI75M1A2tKUQC";

    fn temp(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("ovdj-test-{name}-{}", std::process::id()))
    }

    #[test]
    fn the_web_player_needs_the_owners_app() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let _g = rt.enter();
        let dir = temp("spotify-app");
        let s = Spotify::new(dir.clone(), Options::new(false), tx.clone());
        if cfg!(feature = "browser") {
            assert!(s.login(None).unwrap_err().contains("Client ID in Setup"));
            let s = Spotify::new(dir.clone(), Options { client_id: Some("abc".into()), ..Options::new(false) }, tx);
            let url = s.login(None).unwrap();
            assert!(url.contains("client_id=abc") && url.contains("user-modify-playback-state"), "{url}");
            *s.pending.lock().unwrap() = None;
        }
        save_client_id(&dir, "xyz").unwrap();
        assert_eq!(saved_client_id(&dir).as_deref(), Some("xyz"));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Requirements: SP-16.
    #[cfg(feature = "browser")]
    #[tokio::test]
    async fn a_computer_without_widevine_says_why_it_plays_no_spotify() {
        assert_eq!(no_player("linux", "x86_64"), None);
        assert_eq!(no_player("macos", "aarch64"), None);
        assert_eq!(no_player("windows", "x86_64"), None, "Edge brings Widevine (SP-19)");
        assert_eq!(no_player("linux", "aarch64"), None, "it fetches Widevine (SP-18)");
        let why = no_player("linux", "arm").unwrap();
        let (tx, mut rx) = mpsc::unbounded_channel();
        let dir = temp("spotify-arm");
        // a login kept from another computer is left alone: no player is started for it
        std::fs::create_dir_all(&dir).unwrap();
        login::save(&dir, &Saved { client_id: "abc".into(), refresh: "r".into(), user: None }).unwrap();
        let opts = |sim| Options { client_id: Some("abc".into()), no_player: Some(why.clone()), ..Options::new(sim) };
        let s = Spotify::new(dir.clone(), opts(false), tx.clone());
        s.start();
        assert_eq!((s.status().state, s.status().text.as_deref()), ("off", Some(&*why)));
        assert!(why.contains("Widevine") && why.contains("music folder"), "{why}");
        assert_eq!(s.login(None).unwrap_err(), *why);
        assert_eq!(s.lookup(&parse_link(&format!("spotify:track:{ID}")).unwrap()).await.unwrap_err(), *why);
        assert!(s.take(&format!("spotify:track:{ID}"), 0).unwrap_err().contains("the computer that runs Engine cannot play Spotify"));
        assert!(rx.try_recv().is_err());
        // the simulation needs no browser
        assert_eq!(Spotify::new(dir.clone(), opts(true), tx).status().state, "out");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Requirements: SP-16, SP-18.
    #[cfg(feature = "browser")]
    #[tokio::test]
    async fn widevine_is_fetched_only_when_somebody_asks_and_then_spotify_can_log_in() {
        let dir = temp("spotify-module");
        let new = |module| {
            Spotify::new(
                dir.clone(),
                Options { client_id: Some("abc".into()), module: Some(module), ..Options::new(false) },
                mpsc::unbounded_channel().0,
            )
        };
        async fn until(s: &Arc<Spotify>, state: &str) {
            let mut w = s.watch();
            tokio::time::timeout(Duration::from_secs(20), w.wait_for(|s| s.state == state)).await.expect(state).unwrap();
        }
        // Google is out of reach: it says so, and can be asked again
        let gone = new(widevine::Module { arch: "arm64", service: "http://127.0.0.1:9/".into() });
        gone.start();
        assert_eq!(gone.status().state, "module");
        assert!(gone.status().text.unwrap().contains("Google"));
        assert!(gone.login(None).unwrap_err().contains("Widevine"));
        gone.fetch_module().unwrap();
        until(&gone, "fetching").await;
        gone.logout(None);
        until(&gone, "module").await;
        // it is there: log in; and the next start has it
        let m = widevine::tests::service("1.0", true).await;
        let s = new(m.clone());
        s.fetch_module().unwrap();
        until(&s, "out").await;
        assert!(s.login(None).unwrap().starts_with("https://accounts.spotify.com"));
        assert_eq!(new(m).status().state, "out");
        // a computer whose browser brings it has nothing to fetch
        assert!(Spotify::new(dir.clone(), Options::new(false), mpsc::unbounded_channel().0).fetch_module().is_err());
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A player whose browser is `program`, and that counts how often it is started.
    #[cfg(all(feature = "browser", target_os = "linux"))]
    fn with_browser(launcher: fn(&Spotify, &str) -> Result<Running, Message>) -> Arc<Spotify> {
        let mut s = Spotify::new(
            temp("spotify-restarts"),
            Options { page: Some("http://127.0.0.1:1".into()), ..Options::new(false) },
            mpsc::unbounded_channel().0,
        );
        Arc::get_mut(&mut s).unwrap().launcher = launcher;
        s
    }

    #[cfg(all(feature = "browser", target_os = "linux"))]
    fn run(program: &str, arg: &str) -> Result<Running, Message> {
        struct NoTap;
        impl tap::Tap for NoTap {
            fn browser_env(&self) -> Vec<(String, String)> {
                Vec::new()
            }
            fn watch_pid(&self, _: u32) {}
            fn close(&self) {}
        }
        let child = std::process::Command::new(program).arg(arg).spawn().map_err(|e| Message::from(e.to_string()))?;
        Ok(Running { child, tap: Box::new(NoTap) })
    }

    /// Requirements: SP-11.
    #[cfg(all(feature = "browser", target_os = "linux"))]
    #[tokio::test(start_paused = true)]
    async fn a_browser_that_stops_at_once_is_started_five_times_more_and_then_it_says_so() {
        static STARTS: AtomicU64 = AtomicU64::new(0);
        let s = with_browser(|_, _| {
            STARTS.fetch_add(1, Ordering::SeqCst);
            run("true", "")
        });
        s.start_player();
        tokio::time::sleep(Duration::from_secs(3600)).await;
        assert_eq!(STARTS.load(Ordering::SeqCst), 1 + 5);
        assert_eq!((s.status().state, s.status().text.and_then(|t| t.id())), ("error", Some("spotify.keeps_stopping")));
    }

    /// Requirements: SP-11.
    #[cfg(all(feature = "browser", target_os = "linux"))]
    #[tokio::test(start_paused = true)]
    async fn a_player_that_ran_well_for_a_while_has_its_restarts_again() {
        static STARTS: AtomicU64 = AtomicU64::new(0);
        let s = with_browser(|_, _| {
            STARTS.fetch_add(1, Ordering::SeqCst);
            run("sleep", "600")
        });
        s.start_player();
        // its page is there for some minutes, and then goes, again and again
        for n in 1..=10 {
            let (tx, _rx) = s.page_attach();
            tokio::time::sleep(Duration::from_secs(300)).await;
            s.page_gone(&tx);
            tokio::time::sleep(PAGE_AWAY + Duration::from_secs(5)).await;
            assert_eq!(STARTS.load(Ordering::SeqCst), 1 + n);
        }
        assert_eq!(s.status().state, "connecting");
        // a page that goes at once is no player that runs well
        for _ in 0..10 {
            let (tx, _rx) = s.page_attach();
            tokio::time::sleep(Duration::from_secs(5)).await;
            s.page_gone(&tx);
            tokio::time::sleep(PAGE_AWAY + Duration::from_secs(5)).await;
        }
        assert_eq!(s.status().state, "error");
        s.shutdown();
    }

    /// Requirements: SP-11.
    #[cfg(all(feature = "browser", target_os = "linux"))]
    #[tokio::test]
    async fn a_new_login_starts_the_player_anew() {
        static STARTS: AtomicU64 = AtomicU64::new(0);
        let (tx, mut fails) = mpsc::unbounded_channel();
        let dir = temp("spotify-anew");
        let mut s = Spotify::new(dir.clone(), Options { page: Some("http://127.0.0.1:1".into()), ..Options::new(false) }, tx);
        let me = Arc::get_mut(&mut s).unwrap();
        me.launcher = |_, _| {
            STARTS.fetch_add(1, Ordering::SeqCst);
            run("sleep", "600")
        };
        // nobody is asked for the account's name
        me.http = reqwest::Client::builder().no_proxy().resolve("api.spotify.com", "127.0.0.1:1".parse().unwrap()).build().unwrap();
        let log_in = |who: &str| {
            let saved = Saved { client_id: "abc".into(), refresh: "r".into(), user: Some(who.into()) };
            let token = webapi::Token { access: format!("token of {who}"), until: Instant::now() + Duration::from_secs(3600), playlists: true };
            s.clone().web_login(s.next_turn(), saved, Some(token))
        };
        log_in("Robin").await;
        let (old, mut told) = s.page_attach();
        s.page_said(r#"{"ev":"ready","device":"d1"}"#).await;
        let uri = format!("spotify:track:{ID}");
        s.take(&uri, 0).unwrap();
        s.page_said(r#"{"ev":"error","kind":"account","message":"Premium"}"#).await;
        assert_eq!((s.status().state, STARTS.load(Ordering::SeqCst)), ("error", 1));
        while told.try_recv().is_ok() {}
        log_in("Kim").await;
        assert_eq!(STARTS.load(Ordering::SeqCst), 2, "with the new login, and the old page is gone");
        assert_eq!(fails.try_recv().unwrap().path, uri, "its song ends");
        assert_eq!((s.status().state, s.status().user.as_deref()), ("connecting", Some("Kim")));
        s.page_gone(&old);
        let (_new, mut told) = s.page_attach();
        s.page_said(r#"{"ev":"token"}"#).await;
        assert!(told.try_recv().unwrap().contains("token of Kim"));
        s.page_said(r#"{"ev":"ready","device":"d2"}"#).await;
        assert_eq!(s.status().state, "ready");
        s.shutdown();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[tokio::test]
    async fn sim_login_needs_the_state_from_its_own_login() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let s = Spotify::new(temp("spotify-sim"), Options::new(true), tx);
        assert_eq!(s.status().state, "out");
        assert!(s.code("http://127.0.0.1:8898/login?code=c&state=x", None).unwrap_err().contains("Log in first"));
        let url = s.login(None).unwrap();
        assert!(url.starts_with(AUTH) && url.contains("code_challenge_method=S256") && url.contains("client_id="));
        assert_eq!(s.status().state, "login");
        assert!(s.code("http://127.0.0.1:8898/login?code=c&state=wrong", None).unwrap_err().contains("older login"));
        let state = url.split("state=").nth(1).unwrap().split('&').next().unwrap();
        s.code(&format!("http://127.0.0.1:8898/login?code=c&state={state}"), None).unwrap();
        assert_eq!(s.status().state, "ready");
        assert_eq!(s.status().user.as_deref(), Some("Test User"));
        s.logout(None);
        assert_eq!(s.status().state, "out");
    }

    fn on_a_box(dir: &std::path::Path) -> Arc<Spotify> {
        let s = Spotify::new(dir.into(), Options { lent: true, ..Options::new(true) }, mpsc::unbounded_channel().0);
        s.start();
        s
    }

    /// Made of a device's token number `n`.
    fn key(n: u8) -> Key {
        Key { secret: [n; 32], token: format!("token {n}") }
    }

    fn log_in(s: &Arc<Spotify>, device: &str) {
        let url = s.login(Some((device, &key(1)))).unwrap();
        let state = url.split("state=").nth(1).unwrap().split('&').next().unwrap();
        let back = format!("http://127.0.0.1:8898/login?code=c&state={state}");
        assert!(s.code(&back, Some("Hall phone")).unwrap_err().contains("Another device") && s.code(&back, None).is_err());
        s.code(&back, Some(device)).unwrap();
        assert_eq!(s.status().state, "ready");
    }

    /// Requirements: SP-21, SP-22, SP-23.
    #[tokio::test]
    async fn a_box_forgets_a_login_unless_its_device_keeps_it() {
        let dir = temp("spotify-box");
        let _ = std::fs::remove_dir_all(&dir);
        // what an older version kept there is no login any more
        login::save(&dir, &Saved { client_id: "abc".into(), refresh: "r".into(), user: None }).unwrap();
        let s = on_a_box(&dir);
        assert!(!dir.join("web-login.json").exists());
        assert_eq!((s.status().device, s.status().keep), (None, Some(false)));
        let (key, other) = (key(1), key(2));
        let tablet = Some(("Bench tablet", &key));
        assert_eq!(s.keep(tablet, true).await, Err(NotKept::NotYours), "there is no login");
        std::fs::create_dir_all(dir.join("player-profile/Default")).unwrap();
        log_in(&s, "Bench tablet");
        assert!(!dir.join("player-profile").exists());
        assert_eq!(s.status().device.as_deref(), Some("Bench tablet"));

        // not kept: nothing of it is in the folder, and the next start knows of none
        let files = || std::fs::read_dir(&dir).unwrap().map(|f| f.unwrap().file_name().into_string().unwrap()).collect::<Vec<_>>();
        assert_eq!(files(), Vec::<String>::new());
        let s2 = on_a_box(&dir);
        s2.here("Bench tablet", key.clone());
        assert_eq!((s2.status().state, s2.status().device), ("out", None));

        // kept by its device alone, and back only with it
        assert_eq!(s.keep(Some(("Hall phone", &other)), true).await, Err(NotKept::NotYours));
        s.keep(tablet, true).await.unwrap();
        assert_eq!((s.status().keep, files()), (Some(true), vec!["kept-login.json".to_string()]));
        let s = on_a_box(&dir);
        let st = s.status();
        assert_eq!((st.state, st.device.as_deref(), st.keep, st.user), ("out", Some("Bench tablet"), Some(true), None));
        assert_eq!(st.text.unwrap().id(), Some("spotify.kept"));
        s.here("Hall phone", other.clone());
        assert_eq!(s.status().state, "out");
        s.here("Bench tablet", key.clone());
        assert_eq!((s.status().state, s.status().user.as_deref(), s.status().keep), ("ready", Some("Test User"), Some(true)));

        // kept no longer: still logged in, and the file is gone
        for not_its in [None, Some(("Hall phone", &other))] {
            assert_eq!(s.keep(not_its, false).await, Err(NotKept::NotYours));
        }
        assert_eq!((s.status().keep, files()), (Some(true), vec!["kept-login.json".to_string()]));
        s.keep(tablet, false).await.unwrap();
        assert_eq!((s.status().state, s.status().keep, files()), ("ready", Some(false), Vec::new()));

        // forgotten: only its own device's
        s.keep(tablet, true).await.unwrap();
        s.device_gone("Hall phone", &[]);
        assert_eq!(s.status().state, "ready");
        // it paired once more, on another kind of network: the token that it logged in with is still good
        s.device_gone("Bench tablet", &[other.token.clone(), key.token.clone()]);
        assert_eq!(s.status().state, "ready");
        s.device_gone("Bench tablet", std::slice::from_ref(&other.token));
        let st = s.status();
        assert_eq!((st.state, st.device, st.keep, files()), ("out", None, Some(false), Vec::new()));
        assert_eq!(st.text.unwrap().id(), Some("spotify.left_forgotten"));

        // a kept one that waits: it goes on waiting when its device comes with another token, and is still its device's
        log_in(&s, "Bench tablet");
        s.keep(tablet, true).await.unwrap();
        let s3 = on_a_box(&dir);
        s3.here("Bench tablet", other.clone());
        let st = s3.status();
        assert_eq!((st.state, st.device.as_deref(), st.keep, files().len()), ("out", Some("Bench tablet"), Some(true), 1));
        assert_eq!(st.text.unwrap().id(), Some("spotify.kept_elsewhere"));
        assert_eq!(s3.keep(Some(("Hall phone", &other)), false).await, Err(NotKept::NotYours), "nor may another end it so");
        s3.here("Bench tablet", key.clone());
        assert_eq!((s3.status().state, s3.status().text), ("ready", None));
        // a full card says so, and what is logged in stays
        s3.keep(tablet, false).await.unwrap();
        std::fs::create_dir(dir.join("kept-login.json")).unwrap();
        assert!(matches!(s3.keep(tablet, true).await, Err(NotKept::Failed(_))));
        assert_eq!((s3.status().state, s3.status().keep), ("ready", Some(false)));
        std::fs::remove_dir(dir.join("kept-login.json")).unwrap();

        // a damaged one ends, and a new login takes its place
        for damaged in [true, false] {
            log_in(&s, "Bench tablet");
            s.keep(tablet, true).await.unwrap();
            let s = on_a_box(&dir);
            if damaged {
                s.here("Bench tablet", Key { secret: [9; 32], ..key.clone() });
                assert_eq!((s.status().state, s.status().device), ("out", None));
            } else {
                log_in(&s, "Lobby laptop");
                assert_eq!((s.status().device.as_deref(), s.status().keep), (Some("Lobby laptop"), Some(false)));
            }
            assert_eq!(files(), Vec::<String>::new());
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Requirements: SP-12.
    #[tokio::test]
    async fn another_client_id_logs_out_and_is_kept() {
        let dir = temp("spotify-client-id");
        let (a, b) = ("4f1c0a7be2d94c58a3067d1be95f20ca", "0f1c0a7be2d94c58a3067d1be95f20cb");
        let s = Spotify::new(dir.clone(), Options::new(true), mpsc::unbounded_channel().0);
        for wrong in ["", "abc", "4f1c0a7be2d94c58a3067d1be95f20c!", "4f1c0a7be2d94c58a3067d1be95f20caa"] {
            assert!(s.set_app(wrong).is_err(), "{wrong}");
        }
        s.set_app(a).unwrap();
        assert_eq!((s.status().app.as_deref(), saved_client_id(&dir).as_deref()), (Some(a), Some(a)));
        s.set("ready", Some("Robin".into()), None, None);
        s.set_app(a).unwrap();
        assert_eq!(s.status().state, "ready", "the same one changes nothing");
        s.set_app(b).unwrap();
        assert_eq!((s.status().state, s.status().app.as_deref()), ("out", Some(b)));
        assert_eq!(s.status().keep, None, "this is no box");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Requirements: SP-08.
    #[tokio::test]
    async fn a_song_that_plays_fails_when_spotify_is_logged_out() {
        let (tx, mut rx) = mpsc::unbounded_channel();
        let s = Spotify::new(temp("spotify-out"), Options::new(true), tx);
        let uri = format!("spotify:track:{ID}");
        s.take(&uri, 0).unwrap();
        s.logout(None);
        assert_eq!(rx.try_recv().unwrap().path, uri);
        s.logout(None);
        assert!(rx.try_recv().is_err());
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
        // OVCP's takes: a track that is not available is refused at once.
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

        /// Requirements: RP-186.
        #[tokio::test]
        async fn a_track_made_ready_goes_on_when_it_is_taken() {
            let (s, _) = spotify();
            let (_tx, mut rx) = s.page_attach();
            s.page_said(r#"{"ev":"ready","device":"d1"}"#).await;
            s.prepare(A, 0).unwrap();
            assert_eq!(told(&mut rx), [load(A, 0, true)]);
            assert!(!s.prepared(false) && !s.prepared(true));
            s.page_said(&format!(r#"{{"ev":"loaded","uri":"{A}","took":1900}}"#)).await;
            assert!(s.prepared(true), "over another track the player's word is enough");
            assert!(!s.prepared(false), "else it is to be heard");
            s.pcm().push_live(&[0.0, 0.2], 100);
            assert!(s.prepared(false));
            let n = s.take(A, 0).unwrap();
            assert!(s.has(n) && told(&mut rx).is_empty(), "nothing is loaded again");
            assert_eq!(s.pcm().len(), 2, "and its beginning is not lost");
            // Another is taken instead, or it is dropped.
            s.prepare(A, 0).unwrap();
            s.take(B, 0).unwrap();
            assert_eq!(told(&mut rx), [load(A, 0, true), load(B, 0, true)]);
            s.prepare(A, 0).unwrap();
            s.unprepare();
            assert_eq!(told(&mut rx).len(), 2, "loaded, and paused");
            assert!(!s.prepared(false));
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

        /// Requirements: SP-20.
        #[tokio::test(start_paused = true)]
        async fn a_song_that_is_silent_when_spotify_is_lost_fails() {
            let (s, mut fails) = spotify();
            let (_tx, _rx) = s.page_attach();
            let secs = |n| tokio::time::sleep(Duration::from_secs(n));
            let loaded = format!(r#"{{"ev":"loaded","uri":"{A}","took":100}}"#);
            let (lost, back) = (r#"{"ev":"not_ready"}"#, r#"{"ev":"ready","device":"d1"}"#);
            s.page_said(back).await;
            // Silent, but Spotify is there: a quiet song.
            let n = s.take(A, 0).unwrap();
            s.page_said(&loaded).await;
            secs(60).await;
            assert!(fails.try_recv().is_err());
            // Lost: what was fetched plays on, and then nothing.
            s.page_said(lost).await;
            for _ in 0..8 {
                s.pcm().push_live(&[0.2, 0.2], 100);
                secs(1).await;
            }
            assert!(fails.try_recv().is_err(), "it is heard");
            secs(3).await;
            assert_eq!(fails.try_recv().unwrap().path, A);
            secs(60).await;
            assert!(fails.try_recv().is_err(), "once");
            s.stop_take(n);
            // One that loads, or is paused, is not to be heard yet.
            let n = s.take(A, 0).unwrap();
            secs(20).await;
            s.page_said(&loaded).await;
            s.pause_take(n);
            secs(20).await;
            assert!(fails.try_recv().is_err());
            s.resume_take(n, A, 0).unwrap();
            secs(4).await;
            assert_eq!(fails.try_recv().unwrap().path, A);
            // Spotify is back before the song is silent, and the song goes on.
            s.page_said(back).await;
            s.take(A, 0).unwrap();
            s.page_said(&loaded).await;
            s.page_said(lost).await;
            secs(1).await;
            s.page_said(back).await;
            s.pcm().push_live(&[0.2, 0.2], 100);
            secs(60).await;
            assert!(fails.try_recv().is_err());
            // It is back, but the song is not.
            s.page_said(lost).await;
            secs(1).await;
            s.page_said(back).await;
            secs(4).await;
            assert_eq!(fails.try_recv().unwrap().path, A);
        }

        /// Requirements: SP-08.
        #[tokio::test(start_paused = true)]
        async fn a_song_whose_page_is_gone_fails_and_is_loaded_again_to_go_on() {
            let (s, mut fails) = spotify();
            let secs = |n| tokio::time::sleep(Duration::from_secs(n));
            let loaded = format!(r#"{{"ev":"loaded","uri":"{A}","took":100}}"#);
            let ready = r#"{"ev":"ready","device":"d1"}"#;
            for while_it_loads in [false, true] {
                let (tx, _rx) = s.page_attach();
                s.page_said(ready).await;
                s.take(A, 0).unwrap();
                if !while_it_loads {
                    s.page_said(&loaded).await;
                }
                s.page_gone(&tx);
                secs(5).await;
                assert_eq!(fails.try_recv().unwrap().path, A, "{while_it_loads}");
                secs(60).await;
                assert!(fails.try_recv().is_err(), "once");
            }
            // paused as it went: no failure, and the new page has to load it
            let (tx, _rx) = s.page_attach();
            s.page_said(ready).await;
            let n = s.take(A, 0).unwrap();
            s.page_said(&loaded).await;
            s.pause_take(n);
            s.page_gone(&tx);
            secs(60).await;
            assert!(fails.try_recv().is_err());
            assert!(s.take(B, 0).is_err(), "another song, which reaches no page, does not change that");
            let (tx, mut rx) = s.page_attach();
            s.page_said(ready).await;
            let again = s.resume_take(n, A, 30_000).unwrap();
            assert_eq!(told(&mut rx), [load(A, 30_000, true)]);
            s.page_said(&loaded).await;
            s.pause_take(again);
            assert_eq!(s.resume_take(again, A, 31_000).unwrap(), again, "the new page has it now");
            assert_eq!(told(&mut rx), [PAUSE, RESUME]);
            // played on before there is a new page: it fails, and is loaded when it is asked for once more
            s.pause_take(again);
            s.page_gone(&tx);
            secs(5).await;
            assert!(s.resume_take(again, A, 32_000).is_err());
            assert_eq!(fails.try_recv().unwrap().path, A);
            let (tx, mut rx) = s.page_attach();
            s.page_said(ready).await;
            let n = s.resume_take(again, A, 32_000).unwrap();
            assert_eq!(told(&mut rx), [load(A, 32_000, true)]);
            s.page_said(&loaded).await;
            assert!(s.has(n));
            s.pcm().push_live(&[0.2, 0.2], 100);
            secs(60).await;
            assert!(fails.try_recv().is_err());
            // only the line to the page was away for a moment: the song is heard all the time
            s.page_gone(&tx);
            for _ in 0..2 {
                s.pcm().push_live(&[0.2, 0.2], 100);
                secs(1).await;
            }
            let (_tx, _rx) = s.page_attach();
            s.page_said(ready).await;
            s.pcm().push_live(&[0.2, 0.2], 100);
            secs(60).await;
            assert!(fails.try_recv().is_err());
        }

        /// Spotify's place to renew a login, that gives `answers` one after the other (status and body; the last again and again).
        async fn renews(answers: &'static [(u16, &'static str)]) -> String {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
            let at = format!("http://{}/token", l.local_addr().unwrap());
            tokio::spawn(async move {
                for (status, body) in answers.iter().chain(std::iter::repeat(answers.last().unwrap())) {
                    let (mut c, _) = l.accept().await.unwrap();
                    let _ = c.read(&mut [0; 4096]).await;
                    let head = format!("HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                    let _ = c.write_all(format!("{head}{body}").as_bytes()).await;
                }
            });
            at
        }
        const TOKEN_ANSWER: &str = r#"{"access_token":"new","expires_in":3600}"#;

        /// Logged in with a token that has run out, and the place to renew it.
        fn worn_out(url: String) -> Arc<Spotify> {
            let (mut s, _) = spotify();
            let me = Arc::get_mut(&mut s).unwrap();
            me.token_url = url;
            let old = webapi::Token { access: "old".into(), until: Instant::now(), playlists: true };
            *me.web.get_mut() = Some((Saved { client_id: "abc".into(), refresh: "r".into(), user: None }, Some(old)));
            *me.who.lock().unwrap() = Some("Robin".into());
            me.next_turn();
            s
        }
        async fn until(s: &Arc<Spotify>, state: &str) -> Status {
            let mut w = s.watch();
            tokio::time::timeout(Duration::from_secs(20), w.wait_for(|s| s.state == state)).await.expect(state).unwrap().clone()
        }

        /// Requirements: SP-04.
        #[tokio::test]
        async fn a_login_that_cannot_be_renewed_just_now_is_tried_again_until_it_is() {
            let s = worn_out(renews(&[(503, "{}"), (200, "<html>log in to the hotel's network</html>"), (429, "{}"), (200, TOKEN_ANSWER)]).await);
            let (_tx, mut rx) = s.page_attach();
            s.page_said(r#"{"ev":"ready","device":"d1"}"#).await;
            s.page_said(r#"{"ev":"token"}"#).await;
            let st = s.status();
            assert_eq!((st.state, st.user.as_deref()), ("connecting", Some("Robin")));
            assert!(st.text.unwrap().starts_with(webapi::AWAY));
            // asked once more meanwhile: still one that tries
            s.page_said(r#"{"ev":"token"}"#).await;
            until(&s, "ready").await;
            assert_eq!(told(&mut rx), [r#"{"op":"token","token":"new"}"#]);
            // at a start with a kept login too; the player is not there yet
            let s = worn_out(renews(&[(503, "{}"), (200, TOKEN_ANSWER)]).await);
            s.page_said(r#"{"ev":"token"}"#).await;
            assert_eq!(s.status().state, "connecting");
            tokio::time::sleep(AGAIN * 10).await;
            assert_eq!((s.status().state, s.access().await.as_deref()), ("connecting", Ok("new")));
            assert_eq!(s.status().text.unwrap().id(), Some("spotify.starting"), "Spotify is reached again");
            // what the player said is wrong stays
            let s = worn_out(renews(&[(503, "{}"), (200, TOKEN_ANSWER)]).await);
            let (_tx, mut rx) = s.page_attach();
            s.page_said(r#"{"ev":"ready","device":"d1"}"#).await;
            s.page_said(r#"{"ev":"error","kind":"account","message":"Premium"}"#).await;
            s.page_said(r#"{"ev":"token"}"#).await;
            tokio::time::sleep(AGAIN * 10).await;
            assert_eq!(told(&mut rx), [r#"{"op":"token","token":"new"}"#]);
            assert_eq!((s.status().state, s.status().text.unwrap().id()), ("error", Some("spotify.account")));
        }

        /// Requirements: SP-04.
        #[tokio::test]
        async fn a_login_that_spotify_refuses_is_over() {
            for (body, says) in [(r#"{"error":"invalid_grant"}"#, webapi::EXPIRED), (r#"{"error":"invalid_client"}"#, "invalid_client")] {
                let url =
                    renews(if body.contains("grant") { &[(400, r#"{"error":"invalid_grant"}"#)] } else { &[(400, r#"{"error":"invalid_client"}"#)] })
                        .await;
                let s = worn_out(url);
                s.page_said(r#"{"ev":"token"}"#).await;
                let st = s.status();
                assert_eq!(st.state, "error");
                assert!(st.text.as_ref().unwrap().contains(says), "{:?}", st.text);
            }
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
