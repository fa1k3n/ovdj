//! Spotify (requirements/03-sp-spotify.md): logging in, looking up links, and playing tracks into the
//! engine's own sound output through librespot, so that fades, volume and pausing work as for local files.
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

/// librespot's client ID: Spotify lets it play audio, which a developer app's ID may not.
const CLIENT_ID: &str = "65b708073fc0480ea92a077233ca87bd";
/// Where Spotify sends the browser after the sign in; the engine (or the desktop client) listens there.
pub const REDIRECT: &str = "http://127.0.0.1:8898/login";
const AUTH: &str = "https://accounts.spotify.com/authorize";
const TOKEN: &str = "https://accounts.spotify.com/api/token";
const SCOPES: &[&str] = &["streaming"];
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
            b'%' if i + 2 < b.len() => {
                match u8::from_str_radix(std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("zz"), 16) {
                    Ok(x) => {
                        out.push(x);
                        i += 3;
                        continue;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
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
    /// Take up to `n` samples.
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
}

#[cfg(feature = "spotify")]
struct Live {
    session: librespot_core::session::Session,
    player: Arc<librespot_playback::player::Player>,
}

pub struct Spotify {
    sim: bool,
    dir: PathBuf,
    status: watch::Sender<Status>,
    fails: mpsc::UnboundedSender<Failure>,
    pending: Mutex<Option<Pending>>,
    /// The engine listens on 127.0.0.1:8898 for the browser.
    catching: std::sync::atomic::AtomicBool,
    pcm: Arc<Pcm>,
    /// The URI that plays.
    playing: Mutex<Option<String>>,
    rt: tokio::runtime::Handle,
    #[cfg(feature = "spotify")]
    live: Mutex<Option<Live>>,
}

impl Spotify {
    /// `dir` keeps the login (SP-04). Must be called inside the engine's runtime.
    pub fn new(dir: PathBuf, sim: bool, fails: mpsc::UnboundedSender<Failure>) -> Arc<Spotify> {
        let st = if sim || cfg!(feature = "spotify") {
            Status { state: "out", user: None, text: None, url: None, redirect: REDIRECT, sim }
        } else {
            Status { state: "off", user: None, text: Some("This engine is built without Spotify".into()), url: None, redirect: REDIRECT, sim }
        };
        Arc::new(Spotify {
            sim,
            dir,
            status: watch::channel(st).0,
            fails,
            pending: Mutex::new(None),
            catching: std::sync::atomic::AtomicBool::new(false),
            pcm: Pcm::new(),
            playing: Mutex::new(None),
            rt: tokio::runtime::Handle::current(),
            #[cfg(feature = "spotify")]
            live: Mutex::new(None),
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
    pub fn start(self: &Arc<Self>) {
        #[cfg(feature = "spotify")]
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
        let client = BasicClient::new(ClientId::new(CLIENT_ID.into()))
            .set_auth_uri(AuthUrl::new(AUTH.into()).map_err(|e| e.to_string())?)
            .set_token_uri(TokenUrl::new(TOKEN.into()).map_err(|e| e.to_string())?)
            .set_redirect_uri(RedirectUrl::new(REDIRECT.into()).map_err(|e| e.to_string())?);
        let (challenge, verifier) = PkceCodeChallenge::new_random_sha256();
        let (url, csrf) = client
            .authorize_url(CsrfToken::new_random)
            .add_scopes(SCOPES.iter().map(|s| Scope::new(s.to_string())))
            .set_pkce_challenge(challenge)
            .url();
        *self.pending.lock().unwrap() = Some(Pending { csrf: csrf.secret().clone(), verifier: verifier.secret().clone() });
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
            let client = BasicClient::new(ClientId::new(CLIENT_ID.into()))
                .set_auth_uri(AuthUrl::new(AUTH.into()).expect("auth url"))
                .set_token_uri(TokenUrl::new(TOKEN.into()).expect("token url"))
                .set_redirect_uri(RedirectUrl::new(REDIRECT.into()).expect("redirect url"));
            let http = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().expect("http client");
            let token = client.exchange_code(AuthorizationCode::new(code)).set_pkce_verifier(PkceCodeVerifier::new(p.verifier)).request_async(&http).await;
            match token {
                Ok(t) => me.with_token(t.access_token().secret().clone()).await,
                Err(e) => {
                    tracing::warn!("spotify: the login failed: {e}");
                    me.set("error", None, Some("Spotify did not accept the login. Try again.".into()), None);
                }
            }
        });
        Ok(())
    }

    #[cfg(feature = "spotify")]
    async fn with_token(self: Arc<Self>, token: String) {
        self.connect(librespot_core::authentication::Credentials::with_access_token(token)).await
    }
    #[cfg(not(feature = "spotify"))]
    async fn with_token(self: Arc<Self>, _token: String) {}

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
            let body = format!("<!doctype html><meta charset=utf-8><title>RinkDJ</title><body style=\"font:18px sans-serif;margin:3em\"><p>{}</p>", text.replace('<', "&lt;"));
            let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
        }
    }

    pub fn logout(&self) {
        *self.pending.lock().unwrap() = None;
        self.stop();
        #[cfg(feature = "spotify")]
        if let Some(l) = self.live.lock().unwrap().take() {
            l.player.stop();
            l.session.shutdown();
        }
        let _ = std::fs::remove_file(self.dir.join("credentials.json"));
        self.set("out", None, None, None);
    }

    #[cfg(feature = "spotify")]
    fn cache(&self) -> Option<librespot_core::cache::Cache> {
        use std::os::unix::fs::PermissionsExt;
        std::fs::create_dir_all(&self.dir).ok()?;
        let _ = std::fs::set_permissions(&self.dir, std::fs::Permissions::from_mode(0o700));
        librespot_core::cache::Cache::new(Some(&self.dir), None, None, None).ok()
    }

    #[cfg(feature = "spotify")]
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
                    me.fail(&path, "is not available on Spotify");
                }
            }
        });
        let user = session.username();
        tracing::info!("spotify: logged in");
        *self.live.lock().unwrap() = Some(Live { session, player });
        self.set("ready", Some(user), None, None);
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
                self.fail(uri, "is not available on Spotify");
            }
            return None;
        }
        #[cfg(feature = "spotify")]
        {
            let live = self.live.lock().unwrap();
            let Some(l) = live.as_ref() else {
                drop(live);
                self.fail(uri, "cannot play: Spotify is not logged in");
                return None;
            };
            match librespot_core::SpotifyUri::from_uri(uri) {
                Ok(u) => l.player.load(u, true, (start.max(0.0) * 1000.0) as u32),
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
            self.fail(uri, "is not available on Spotify");
        }
        None
    }

    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    pub fn pause(&self) {
        #[cfg(feature = "spotify")]
        if let Some(l) = self.live.lock().unwrap().as_ref() {
            l.player.pause();
        }
    }
    #[cfg_attr(not(feature = "audio"), allow(dead_code))]
    pub fn resume(&self) {
        #[cfg(feature = "spotify")]
        if let Some(l) = self.live.lock().unwrap().as_ref() {
            l.player.play();
        }
    }
    pub fn stop(&self) {
        *self.playing.lock().unwrap() = None;
        #[cfg(feature = "spotify")]
        if let Some(l) = self.live.lock().unwrap().as_ref() {
            l.player.stop();
        }
        self.pcm.clear();
    }
}

#[cfg(feature = "spotify")]
struct PcmSink(Arc<Pcm>);

#[cfg(feature = "spotify")]
impl librespot_playback::audio_backend::Sink for PcmSink {
    fn write(&mut self, packet: librespot_playback::decoder::AudioPacket, _: &mut librespot_playback::convert::Converter) -> librespot_playback::audio_backend::SinkResult<()> {
        if let librespot_playback::decoder::AudioPacket::Samples(s) = packet {
            self.0.push(&s);
        }
        Ok(())
    }
}

#[cfg(feature = "spotify")]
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
        let s = Spotify::new(std::env::temp_dir().join("rinkdj-test-spotify"), true, tx);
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
        let s = Spotify::new(std::env::temp_dir().join("rinkdj-test-spotify2"), true, tx);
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
        let s = Spotify::new(std::env::temp_dir().join("rinkdj-test-spotify3"), false, tx);
        s.play("spotify:track:demo-blue-line-blues", 0.0);
        assert!(rx.try_recv().is_err(), "no failure for a demo track");
        s.play(&format!("spotify:track:{ID}"), 0.0);
        let f = rx.try_recv().expect("a real track fails without a login");
        assert!(f.text.contains("not logged in") || f.text.contains("built without"), "{}", f.text);
    }
}
