//! OV DJ's Spotify (requirements/03-sp-spotify.md), used by the OVCP server: logging in,
//! looking up links, and playing tracks through the program's own mix, so that fades, volume and pausing work as
//! for local files.
//!
//! Without features this crate is only the parts without I/O: links, the login's redirect, the status, the
//! simulation's tracks and the PCM buffer. The features add the rest:
//! - `service`: [`Spotify`], the login (PKCE) and the status as it changes; `--spotify-sim` works with this alone.
//! - `browser`: **the web player** (SP-11): Spotify's Web Playback SDK in a browser the program starts
//!   ([browser]), logged in with the owner's own developer app ([webapi]), its sound taken in through the [tap].
//! - `audio`: the samples as a rodio source ([`PcmSource`]).
//!
//! With `--spotify-sim` a simulation stands in for Spotify (SP-10): any login works, links give made-up
//! tracks, and a track whose ID starts with 0000 is not available. The demo's Spotify tracks
//! (`spotify:track:demo-…`) are stand-ins: they play silently, logged in or not.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
#[cfg(feature = "audio")]
use std::time::Duration;

use ovdj_names::Message;
use serde::Serialize;

#[cfg(feature = "browser")]
pub mod browser;
#[cfg(feature = "browser")]
pub mod level;
#[cfg(feature = "service")]
mod login;
#[cfg(feature = "service")]
mod service;
#[cfg(feature = "browser")]
pub mod tap;
#[cfg(feature = "browser")]
pub mod webapi;
#[cfg(feature = "browser")]
pub mod widevine;

#[cfg(feature = "service")]
pub use service::*;

/// Where Spotify sends the browser after the sign in; the program (or the desktop client) listens there.
pub const REDIRECT: &str = "http://127.0.0.1:8898/login";
pub const AUTH: &str = "https://accounts.spotify.com/authorize";
pub const TOKEN: &str = "https://accounts.spotify.com/api/token";
/// Tracks one playlist or album adds at most.
pub const MAX_TRACKS: usize = 200;
/// Samples are interleaved stereo at this rate.
pub const RATE: usize = 44_100;
/// Shown when Spotify will not stream a track, for example when it refuses the audio key.
pub const UNPLAYABLE: &str = "could not be played: Spotify refused to stream it";

/// What a login kept on a box is encrypted with (#733): made from the token of the device that logged in.
#[derive(Clone, PartialEq, Eq)]
pub struct Key {
    pub secret: [u8; 32],
    /// Which token it was made from, as the box knows it (its hash): a device may have more than one, and nothing can be opened with this.
    pub token: String,
}

/// Never the key itself: jobs are printed.
impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(…)")
    }
}

/// Is this a Spotify app's Client ID, as far as can be seen: 32 letters and digits?
pub fn is_client_id(s: &str) -> bool {
    s.len() == 32 && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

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

/// A track that a link gave.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    /// `spotify:track:ID`
    pub uri: String,
    pub title: String,
    pub artist: String,
    /// Its length in ms.
    pub ms: u64,
    /// The album cover's address (an `https://i.scdn.co/…` image, or a `data:` one in the simulation); None when
    /// Spotify gave none.
    pub art: Option<String>,
}

/// The simulation's cover: a 2×2 PNG as a `data:` address, so tests show art with no network.
pub const SIM_ART: &str =
    "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAIAAAACCAIAAAD91JpzAAAAEklEQVR4nGM4EWVzIsqGAUIBACiGBXknl9AjAAAAAElFTkSuQmCC";

/// One of the demo game's made-up Spotify tracks.
pub fn is_demo(uri: &str) -> bool {
    uri.starts_with("spotify:track:demo-")
}

/// Made-up tracks for the simulation: a track gives one, an album or a playlist three.
pub fn sim_tracks(link: &Link) -> Vec<Track> {
    let one = |id: &str, n: usize| Track {
        uri: format!("spotify:track:{id}"),
        title: format!("Sim {} {}", &id[..6], n),
        artist: "Spotify (simulated)".into(),
        ms: 180_000 + n as u64 * 1000,
        art: Some(SIM_ART.into()),
    };
    match link.kind {
        Kind::Track => vec![one(&link.id, 1)],
        _ => (1..=3).map(|n| one(&format!("{n}{}", &link.id[1..]), n)).collect(),
    }
}

/// A file to find on Spotify (#176).
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    pub title: String,
    /// Empty when the file does not say.
    pub artist: String,
    pub ms: u64,
    pub isrc: Option<String>,
}

/// A track that may be the one wanted.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub track: Track,
    /// Found by the recording's code, not by its name. A code can still be wrong in a file's tag.
    pub isrc: bool,
}

/// The likeliest first: by the recording's code, then the same title, the same artist, and the nearest in length. A live take or
/// a remaster has a title of its own, and goes after.
pub fn likeliest(want: &Wanted, found: &mut [Found]) {
    let plain = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    let (title, artist) = (plain(&want.title), plain(&want.artist));
    // "Song (feat. X)" and "Song - Radio Edit" are nearer than another song.
    let start = |s: &str| plain(s.split(['(', '[']).next().unwrap_or(s).split(" - ").next().unwrap_or(s));
    found.sort_by_key(|f| {
        let t = plain(&f.track.title);
        let title = if t == title {
            0
        } else if start(&f.track.title) == start(&want.title) {
            1
        } else {
            2
        };
        (!f.isrc, title, plain(&f.track.artist) != artist, f.track.ms.abs_diff(want.ms))
    });
}

/// Made-up suggestions for the simulation: the song, a live take and a remaster; none for a title with "unknown" in it.
pub fn sim_find(want: &Wanted) -> Vec<Found> {
    if want.title.to_lowercase().contains("unknown") {
        return Vec::new();
    }
    let id: String = want.title.chars().filter(char::is_ascii_alphanumeric).take(21).collect();
    let one = |n: usize, title: String, ms: u64, isrc: bool| Found {
        track: Track { uri: format!("spotify:track:{n}{id:0>21}"), title, artist: want.artist.clone(), ms, art: Some(SIM_ART.into()) },
        isrc,
    };
    let mut all = vec![
        one(1, format!("{} - Live", want.title), want.ms + 12_000, false),
        one(2, format!("{} - Remastered", want.title), want.ms + 900, false),
        one(3, want.title.clone(), want.ms + 200, want.isrc.is_some()),
    ];
    likeliest(want, &mut all);
    all
}

/// How a lookup fails for a playlist whose songs Spotify does not give: it does so only to its owner and those who share in it.
pub const NOT_YOURS: &str = "Spotify only gives the songs of your own playlists";
/// The same with a login from before OV DJ asked for leave to read playlists: it may be a private one of their own.
pub const ASK_AGAIN: &str = "Log in to Spotify again to read your private playlists";

/// In the simulation, a playlist whose ID starts with 0000 is somebody else's, and with 0002 the login is from before #922.
pub fn sim_refused(link: &Link) -> Option<&'static str> {
    match &link.id[..4] {
        "0000" if link.kind == Kind::Playlist => Some(NOT_YOURS),
        "0002" if link.kind == Kind::Playlist => Some(ASK_AGAIN),
        _ => None,
    }
}

/// In the simulation, a track whose ID starts with 0000 is not available.
pub fn sim_unavailable(uri: &str) -> bool {
    uri.rsplit(':').next().is_some_and(|id| id.starts_with("0000"))
}

/// In the simulation, a track whose ID starts with 0001 never begins to sound (#418).
pub fn sim_never(uri: &str) -> bool {
    uri.starts_with("spotify:") && uri.rsplit(':').next().is_some_and(|id| id.starts_with("0001"))
}

/// What every controller shows about Spotify (SP-05).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Status {
    /// off: built without Spotify, or not for this computer (SP-16) · module: Widevine has to be fetched first (SP-18), and `text` says why or what went wrong · fetching: it is being fetched · out: not logged in · login: waiting for the sign in · connecting · ready · error
    pub state: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user: Option<String>,
    /// Why it is off or failed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(serialize_with = "as_text")]
    pub text: Option<Message>,
    /// The sign-in page, while the state is login.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Where the browser ends up, for the controllers that catch it themselves.
    pub redirect: &'static str,
    pub sim: bool,
    /// The Client ID of the owner's Spotify app; no secret.
    pub app: Option<String>,
    /// On a box (#733): the paired device whose login it is, or that is logging in.
    pub device: Option<String>,
    /// On a box: whether that login is kept. None elsewhere.
    pub keep: Option<bool>,
}

fn as_text<S: serde::Serializer>(m: &Option<Message>, s: S) -> Result<S::Ok, S::Error> {
    m.as_deref().serialize(s)
}

impl Status {
    pub fn off(text: &str) -> Status {
        Status { state: "off", user: None, text: Some(text.into()), url: None, redirect: REDIRECT, sim: false, app: None, device: None, keep: None }
    }
}

/// −80 dBFS: what is not louder is the noise of nothing.
const NOTHING: f32 = 1e-4;

/// Samples on their way to the program's output: from the tap.
pub struct Pcm {
    q: Mutex<VecDeque<f32>>,
    epoch: AtomicU64,
    /// How many times sound came in, not silence.
    heard: AtomicU64,
}

impl Pcm {
    pub fn new() -> Arc<Pcm> {
        Arc::new(Pcm { q: Mutex::new(VecDeque::new()), epoch: AtomicU64::new(0), heard: AtomicU64::new(0) })
    }
    /// Add live samples without waiting: the oldest go when more than `keep` wait (the tap, SP-11).
    pub fn push_live(&self, s: &[f32], keep: usize) {
        if s.iter().any(|s| s.abs() > NOTHING) {
            self.heard.fetch_add(1, Ordering::Relaxed);
        }
        let mut q = self.q.lock().unwrap();
        q.extend(s);
        let over = q.len().saturating_sub(keep);
        let n = (over + over % 2).min(q.len());
        q.drain(..n);
    }
    /// Take up to `n` samples.
    pub fn take(&self, n: usize, into: &mut VecDeque<f32>) {
        let mut q = self.q.lock().unwrap();
        let n = n.min(q.len());
        into.extend(q.drain(..n));
    }
    pub fn clear(&self) {
        self.epoch.fetch_add(1, Ordering::SeqCst);
        self.q.lock().unwrap().clear();
    }
    pub fn len(&self) -> usize {
        self.q.lock().unwrap().len()
    }
    /// Another number than before: sound came in since.
    pub fn heard(&self) -> u64 {
        self.heard.load(Ordering::Relaxed)
    }
    /// What waits is louder than the noise of nothing.
    pub fn sounds(&self) -> bool {
        self.q.lock().unwrap().iter().any(|s| s.abs() > NOTHING)
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

/// The output reads Spotify's samples from this; silence while none have come.
#[cfg(feature = "audio")]
pub struct PcmSource {
    pcm: Arc<Pcm>,
    local: VecDeque<f32>,
    /// The buffer's clears seen: what was taken before a clear is dropped too.
    epoch: u64,
}

#[cfg(feature = "audio")]
impl PcmSource {
    pub fn new(pcm: Arc<Pcm>) -> PcmSource {
        let epoch = pcm.epoch.load(Ordering::Relaxed);
        PcmSource { pcm, local: VecDeque::new(), epoch }
    }
}

#[cfg(feature = "audio")]
impl Iterator for PcmSource {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let e = self.pcm.epoch.load(Ordering::Relaxed);
        if e != self.epoch {
            self.epoch = e;
            self.local.clear();
        }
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
    fn sim_tracks_and_unavailable_ones() {
        let t = sim_tracks(&parse_link(&format!("spotify:track:{ID}")).unwrap());
        assert_eq!(
            t,
            [Track {
                uri: format!("spotify:track:{ID}"),
                title: "Sim 4uLU6h 1".into(),
                artist: "Spotify (simulated)".into(),
                ms: 181_000,
                art: Some(SIM_ART.into())
            }]
        );
        assert_eq!(sim_tracks(&parse_link(&format!("spotify:album:{ID}")).unwrap()).len(), 3);
        assert!(sim_unavailable("spotify:track:0000U6hMCjMI75M1A2tKUQ") && !sim_unavailable(&t[0].uri));
    }

    /// RP-117.
    #[test]
    fn the_likeliest_track_comes_first() {
        let want = Wanted { title: "Rock The Rink".into(), artist: "The Zambonis".into(), ms: 100_000, isrc: None };
        let f = |title: &str, artist: &str, ms, isrc| Found {
            track: Track { uri: format!("{title}/{artist}/{ms}"), title: title.into(), artist: artist.into(), ms, art: None },
            isrc,
        };
        let mut all = vec![
            f("Another Song", "The Zambonis", 100_000, false),
            f("Rock the Rink (Live)", "The Zambonis", 100_000, false),
            f("Rock The Rink", "A Cover Band", 100_000, false),
            f("Rock the rink", "the zambonis", 104_000, false),
            f("Rock The Rink", "The Zambonis", 100_300, false),
            f("Rink Rock", "Zambonis", 90_000, true),
        ];
        likeliest(&want, &mut all);
        let order: Vec<&str> = all.iter().map(|f| f.track.uri.as_str()).collect();
        assert_eq!(
            order,
            [
                "Rink Rock/Zambonis/90000",
                "Rock The Rink/The Zambonis/100300",
                "Rock the rink/the zambonis/104000",
                "Rock The Rink/A Cover Band/100000",
                "Rock the Rink (Live)/The Zambonis/100000",
                "Another Song/The Zambonis/100000"
            ]
        );
        let sim = sim_find(&want);
        assert!(sim[0].track.title == want.title && sim.iter().all(|f| parse_link(&f.track.uri).is_some()));
    }

    #[test]
    fn pcm_takes_what_was_pushed_and_clear_empties_it() {
        let p = Pcm::new();
        p.push_live(&[0.5, -0.5, 0.25], 10);
        let mut got = VecDeque::new();
        p.take(2, &mut got);
        assert_eq!(got, [0.5, -0.5]);
        assert_eq!(p.len(), 1);
        p.clear();
        assert!(p.is_empty());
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
}
