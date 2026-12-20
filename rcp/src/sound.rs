//! The sound edge: carries out the core's [`Audio`] instructions. One voice per lane; all lanes of a channel go
//! to one output, mixed. Fades, pause and resume, duck, lane volume and master volume are levels moved in small
//! steps (every 10 ms); each is mapped to a gain through the channel's [`Curve`] and the gains multiply, so a fade
//! is a smooth ramp that sounds even, not a jump.
//!
//! The logic here has no device: [`Sound`] drives a [`Device`] and its [`Voice`]s, which are rodio in the server
//! (feature `sound`, [`Speakers`]) and a fake in the tests. The time is milliseconds handed in, as in the core.
//!
//! Spotify tracks (`spotify:track:…`) are voices too ([`Device::open_spotify`]): their sound comes from Spotify's
//! one player, so only one can sound at a time. A Spotify voice that would start (or resume) while another still
//! sounds waits until that one's fade is over: the core's dip makes those fades short. The hot cue
//! ([`Audio::Cue`]) is loaded into the player, paused, whenever no Spotify voice sounds.
//!
//! A song that cannot play (no file, cannot be decoded) goes back as [`Report::Failed`], so the core ends the
//! lane `FAILED`. The output's health goes back as [`Report::Output`], as in the engine: `missing` (no device
//! yet), `lost` (gone while running), `ok`; a missing or lost device is tried again every 2 s.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::core::{Audio, Curve};
use crate::line::{Addr, MixerProp};

/// Clip names to files. The media scanner will give `MediaIndex::path(clip)`; until then [`Folder`].
pub trait Locate: Send {
    fn path(&self, clip: &str) -> Option<PathBuf>;
}

/// The file types tried, in this order.
pub const EXTENSIONS: [&str; 6] = ["mp3", "flac", "ogg", "wav", "m4a", "opus"];

/// Clips in a folder: `clip` is the first of `DIR/clip.mp3`, `.flac`, … that exists.
pub struct Folder(pub PathBuf);

impl Locate for Folder {
    fn path(&self, clip: &str) -> Option<PathBuf> {
        // A clip name never leaves the folder.
        let rel = Path::new(clip);
        if clip.is_empty() || !rel.components().all(|c| matches!(c, std::path::Component::Normal(_))) {
            return None;
        }
        EXTENSIONS.iter().map(|e| self.0.join(format!("{clip}.{e}"))).find(|p| p.is_file())
    }
}

/// One playing clip on the output.
pub trait Voice {
    /// The gain, 0 to 1, that the voice plays at from now.
    fn gain(&mut self, g: f32);
    fn pause(&mut self);
    fn play(&mut self);
    fn stop(&mut self);
}

/// The sound output: opens clips as voices and says how the device is.
pub trait Device {
    /// A voice for the file, from `from` ms, at gain 0. `Ok(None)`: the file is good but there is no output now.
    /// The error is words for the operator.
    fn open(&mut self, channel: u32, path: &Path, from: u64) -> Result<Option<Box<dyn Voice>>, String>;
    /// Called every few ms: the output's health when it changed. Voices are gone once it is not `ok`.
    fn check(&mut self, now: u64) -> Option<Health>;
    /// A voice for a Spotify track from `from` ms, at gain 0: it takes Spotify's one player. A voice that lost the
    /// player to another, then is told to play, loads its track again where it was.
    fn open_spotify(&mut self, _channel: u32, _uri: &str, _from: u64) -> Result<Option<Box<dyn Voice>>, String> {
        Err("could not be played: this server plays no Spotify".into())
    }
    /// Hold a Spotify track paused at `from` in the player, so that opening it starts it in ms.
    fn cue_spotify(&mut self, _uri: &str, _from: u64) {}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Output {
    Ok,
    /// No output device was found; tried again every 2 s.
    Missing,
    /// The device went away while running; tried again every 2 s.
    Lost,
}

impl Output {
    pub fn as_str(self) -> &'static str {
        match self {
            Output::Ok => "ok",
            Output::Missing => "missing",
            Output::Lost => "lost",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Health {
    pub output: Output,
    pub error: Option<String>,
}

/// What goes back to the hub.
#[derive(Clone, Debug, PartialEq)]
pub enum Report {
    /// The song in this lane cannot play; the core ends it `FAILED`.
    Failed { lane: Addr, error: String },
    /// The output changed (one output for every channel for now).
    Output(Health),
}

/// A level moving in a straight line from `from` to `to` over `ms`, from `t0`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ramp {
    from: f32,
    to: f32,
    t0: u64,
    ms: u64,
}

impl Ramp {
    fn at(level: f32) -> Ramp {
        Ramp { from: level, to: level, t0: 0, ms: 0 }
    }
    fn value(&self, now: u64) -> f32 {
        let t = now.saturating_sub(self.t0);
        if t >= self.ms { self.to } else { self.from + (self.to - self.from) * t as f32 / self.ms as f32 }
    }
    fn go(&mut self, to: f32, ms: u64, now: u64) {
        *self = Ramp { from: self.value(now), to, t0: now, ms };
    }
    fn done(&self, now: u64) -> bool {
        now.saturating_sub(self.t0) >= self.ms
    }
}

/// What a voice does when its fade is over.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Then {
    Play,
    Pause,
    Stop,
}

struct Playing {
    voice: Box<dyn Voice>,
    fade: Ramp,
    then: Then,
    paused: bool,
    spotify: bool,
    /// A paused Spotify voice told to resume while another still sounds: when, and its fade in.
    wait: Option<(u64, u64)>,
}

impl Playing {
    /// A Spotify voice that has the player's sound now, or until its fade out is over.
    fn sounds_spotify(&self) -> bool {
        self.spotify && !self.paused && self.wait.is_none()
    }
}

/// A Spotify track waiting to start until the one that sounds has faded out.
struct Held {
    clip: String,
    from: u64,
    fade_in: u64,
    until: u64,
    paused: bool,
}

#[derive(Default)]
struct LaneSound {
    volume: Option<Ramp>,
    now: Option<Playing>,
    /// Voices fading out to stop, while a new song may already start in the lane.
    leaving: Vec<Playing>,
    held: Option<Held>,
}

/// The hot Spotify cue, and whether it is in the player.
struct Hot {
    lane: Addr,
    clip: String,
    from: u64,
    loaded: bool,
}

struct ChannelSound {
    duck: Ramp,
    master: Ramp,
    curve: Curve,
}

pub struct Sound<D: Device> {
    pub device: D,
    locate: Box<dyn Locate>,
    lanes: HashMap<Addr, LaneSound>,
    channels: HashMap<u32, ChannelSound>,
    hot: Option<Hot>,
    /// The output is there (as `check` last said).
    up: bool,
}

impl<D: Device> Sound<D> {
    pub fn new(device: D, locate: Box<dyn Locate>) -> Sound<D> {
        Sound { device, locate, lanes: HashMap::new(), channels: HashMap::new(), hot: None, up: true }
    }

    /// When the Spotify voices that sound (but in lane `except`'s `now`) are silent: `None` when none sounds, `MAX`
    /// when one plays on with no end.
    fn spotify_busy(&self, except: Addr, now: u64) -> Option<u64> {
        let mut until = None;
        for (a, l) in &self.lanes {
            let mine = l.now.iter().filter(|_| *a != except);
            for p in mine.chain(l.leaving.iter()).filter(|p| p.sounds_spotify()) {
                let end = if p.then == Then::Play { u64::MAX } else { p.fade.t0 + p.fade.ms };
                until = Some(until.unwrap_or(0).max(end.max(now)));
            }
        }
        until
    }

    /// Silence at once the Spotify voices that still sound, but lane `except`'s: they lose the player.
    fn cut_spotify(&mut self, except: Addr, now: u64) {
        for (a, l) in self.lanes.iter_mut() {
            if let Some(p) = l.now.as_mut().filter(|p| *a != except && p.sounds_spotify()) {
                p.voice.gain(0.0);
                p.voice.pause();
                p.fade = Ramp::at(0.0);
                p.paused = true;
                if p.then == Then::Play {
                    p.then = Then::Pause;
                }
            }
            l.leaving.retain_mut(|p| {
                if p.sounds_spotify() {
                    p.voice.stop();
                    return false;
                }
                true
            });
        }
        let _ = now;
    }

    /// A Spotify voice takes the player: the hot cue is used up when it is this track, else it must load again.
    fn took_player(&mut self, lane: Addr, clip: Option<(&str, u64)>) {
        if let Some(h) = &mut self.hot {
            if clip.is_some_and(|(c, f)| h.lane == lane && h.clip == c && h.from == f) {
                self.hot = None;
            } else {
                h.loaded = false;
            }
        }
    }

    /// Open a Spotify voice in `lane` now; a failure is reported.
    #[allow(clippy::too_many_arguments)]
    fn open_spotify(&mut self, lane: Addr, clip: &str, from: u64, fade_in: u64, paused: bool, now: u64, reports: &mut Vec<Report>) {
        self.cut_spotify(lane, now);
        self.took_player(lane, Some((clip, from)));
        match self.device.open_spotify(lane.channel, clip, from) {
            Ok(Some(mut voice)) => {
                let mut fade = Ramp::at(0.0);
                let then = if paused {
                    voice.pause();
                    Then::Pause
                } else {
                    fade.go(1.0, fade_in, now);
                    Then::Play
                };
                let p = Playing { voice, fade, then, paused, spotify: true, wait: None };
                self.lanes.entry(lane).or_default().now = Some(p);
            }
            Ok(None) => {}
            Err(e) => reports.push(Report::Failed { lane, error: format!("{clip} {e}") }),
        }
    }

    fn channel(&mut self, c: u32) -> &mut ChannelSound {
        self.channels.entry(c).or_insert(ChannelSound { duck: Ramp::at(1.0), master: Ramp::at(1.0), curve: Curve::default() })
    }

    /// Carry out one instruction; a song that cannot play is reported.
    pub fn apply(&mut self, a: &Audio, now: u64) -> Vec<Report> {
        let mut reports = Vec::new();
        match a {
            Audio::Start { lane, clip, from, fade_in } => {
                let l = self.lanes.entry(*lane).or_default();
                l.held = None;
                if let Some(mut old) = l.now.take() {
                    old.fade.go(0.0, 0, now);
                    old.then = Then::Stop;
                    l.leaving.push(old);
                }
                if crate::core::is_spotify(clip) {
                    match self.spotify_busy(*lane, now) {
                        Some(until) if until > now && until != u64::MAX => {
                            let held = Held { clip: clip.clone(), from: *from, fade_in: *fade_in, until, paused: false };
                            self.lanes.get_mut(lane).expect("lane").held = Some(held);
                        }
                        _ => self.open_spotify(*lane, clip, *from, *fade_in, false, now, &mut reports),
                    }
                    reports.extend(self.step(now));
                    return reports;
                }
                let opened = match self.locate.path(clip) {
                    None => Err(format!("{clip} could not be played: no such file")),
                    Some(p) => self.device.open(lane.channel, &p, *from).map_err(|e| format!("{clip} {e}")),
                };
                match opened {
                    Ok(Some(voice)) => {
                        let mut fade = Ramp::at(0.0);
                        fade.go(1.0, *fade_in, now);
                        let p = Playing { voice, fade, then: Then::Play, paused: false, spotify: false, wait: None };
                        self.lanes.get_mut(lane).expect("lane").now = Some(p);
                    }
                    Ok(None) => {} // no output now; the hub replays it when the output is back
                    Err(error) => reports.push(Report::Failed { lane: *lane, error }),
                }
            }
            Audio::Stop { lane, fade } => {
                if let Some(l) = self.lanes.get_mut(lane) {
                    l.held = None;
                    if let Some(mut p) = l.now.take() {
                        p.wait = None;
                        p.fade.go(0.0, *fade, now);
                        p.then = Then::Stop;
                        l.leaving.push(p);
                    }
                }
            }
            Audio::Pause { lane, fade } => {
                if let Some(h) = self.lanes.get_mut(lane).and_then(|l| l.held.as_mut()) {
                    h.paused = true;
                }
                if let Some(p) = self.lanes.get_mut(lane).and_then(|l| l.now.as_mut()) {
                    p.wait = None;
                    p.fade.go(0.0, *fade, now);
                    p.then = Then::Pause;
                }
            }
            Audio::Resume { lane, fade_in } => {
                if let Some(h) = self.lanes.get_mut(lane).and_then(|l| l.held.as_mut()) {
                    h.paused = false;
                    h.fade_in = *fade_in;
                }
                let spotify_paused = self.lanes.get(lane).and_then(|l| l.now.as_ref()).is_some_and(|p| p.spotify && p.paused);
                let busy = if spotify_paused { self.spotify_busy(*lane, now) } else { None };
                if let Some(until) = busy.filter(|u| *u > now && *u != u64::MAX) {
                    // Another Spotify track still fades out: this one goes on when it is silent.
                    if let Some(p) = self.lanes.get_mut(lane).and_then(|l| l.now.as_mut()) {
                        p.wait = Some((until, *fade_in));
                        p.then = Then::Play;
                    }
                } else {
                    if spotify_paused {
                        self.cut_spotify(*lane, now);
                        self.took_player(*lane, None);
                    }
                    if let Some(p) = self.lanes.get_mut(lane).and_then(|l| l.now.as_mut()) {
                        if std::mem::take(&mut p.paused) {
                            p.voice.play();
                        }
                        p.fade.go(1.0, *fade_in, now);
                        p.then = Then::Play;
                    }
                }
            }
            Audio::Cue { lane, clip, from } => {
                self.hot = Some(Hot { lane: *lane, clip: clip.clone(), from: *from, loaded: false });
            }
            Audio::Level { target, prop, level, ms } => {
                let level = *level as f32;
                match prop {
                    MixerProp::Volume => self.lanes.entry(*target).or_default().volume.get_or_insert(Ramp::at(1.0)).go(level, *ms, now),
                    MixerProp::Duck => self.channel(target.channel).duck.go(level, *ms, now),
                    MixerProp::MasterVolume => self.channel(target.channel).master.go(level, *ms, now),
                }
            }
            Audio::Curve { channel, curve } => self.channel(*channel).curve = *curve,
        }
        reports.extend(self.step(now));
        reports
    }

    /// Spotify voices whose turn has come, now that the one before is silent; and the hot cue, when no Spotify voice
    /// sounds.
    fn spotify_turns(&mut self, now: u64, reports: &mut Vec<Report>) {
        let due: Vec<Addr> = self.lanes.iter().filter(|(_, l)| l.held.as_ref().is_some_and(|h| h.until <= now)).map(|(a, _)| *a).collect();
        for a in due {
            match self.spotify_busy(a, now) {
                Some(u) if u > now && u != u64::MAX => self.lanes.get_mut(&a).expect("lane").held.as_mut().expect("held").until = u,
                _ => {
                    let h = self.lanes.get_mut(&a).expect("lane").held.take().expect("held");
                    self.open_spotify(a, &h.clip, h.from, h.fade_in, h.paused, now, reports);
                }
            }
        }
        let waking: Vec<Addr> =
            self.lanes.iter().filter(|(_, l)| l.now.as_ref().and_then(|p| p.wait).is_some_and(|(u, _)| u <= now)).map(|(a, _)| *a).collect();
        for a in waking {
            match self.spotify_busy(a, now) {
                Some(u) if u > now && u != u64::MAX => {
                    let p = self.lanes.get_mut(&a).and_then(|l| l.now.as_mut()).expect("voice");
                    p.wait = p.wait.map(|(_, f)| (u, f));
                }
                _ => {
                    self.cut_spotify(a, now);
                    self.took_player(a, None);
                    let p = self.lanes.get_mut(&a).and_then(|l| l.now.as_mut()).expect("voice");
                    let (_, fade_in) = p.wait.take().expect("wait");
                    p.paused = false;
                    p.voice.play();
                    p.fade.go(1.0, fade_in, now);
                }
            }
        }
        let quiet = self.up
            && self.spotify_busy(Addr { channel: 0, layer: None }, now).is_none_or(|u| u <= now)
            && self.lanes.values().all(|l| l.held.is_none());
        if let Some(h) = self.hot.as_mut().filter(|h| quiet && !h.loaded) {
            h.loaded = true;
            self.device.cue_spotify(&h.clip, h.from);
        }
    }

    /// Move the gains to where they are at `now`, pause or stop voices whose fade is over, and look at the device.
    pub fn step(&mut self, now: u64) -> Vec<Report> {
        let mut reports = Vec::new();
        if let Some(h) = self.device.check(now) {
            self.up = h.output == Output::Ok;
            if !self.up {
                // The voices went with the device.
                for l in self.lanes.values_mut() {
                    l.now = None;
                    l.leaving.clear();
                    l.held = None;
                }
                if let Some(h) = &mut self.hot {
                    h.loaded = false;
                }
            }
            reports.push(Report::Output(h));
        }
        self.spotify_turns(now, &mut reports);
        for (a, l) in self.lanes.iter_mut() {
            let ch = self.channels.get(&a.channel);
            let curve = ch.map_or(Curve::default(), |c| c.curve);
            let g = |level: f32| curve.gain(level as f64) as f32;
            let mix = ch.map_or(1.0, |c| g(c.duck.value(now)) * g(c.master.value(now))) * l.volume.map_or(1.0, |v| g(v.value(now)));
            for p in l.now.iter_mut().chain(l.leaving.iter_mut()) {
                p.voice.gain(g(p.fade.value(now)) * mix);
                if p.fade.done(now) && p.then == Then::Pause && !p.paused {
                    p.voice.pause();
                    p.paused = true;
                }
            }
            l.leaving.retain_mut(|p| {
                let done = p.fade.done(now);
                if done {
                    p.voice.stop();
                }
                !done
            });
        }
        reports
    }
}

/// The sound edge on its own thread: send it instructions; what it reports goes to `report`.
#[derive(Clone)]
pub struct Handle {
    tx: mpsc::Sender<Audio>,
}

impl Handle {
    pub fn send(&self, a: Audio) {
        let _ = self.tx.send(a);
    }
}

/// How often the gains move.
pub const STEP: Duration = Duration::from_millis(10);

/// Start the sound thread. The device is made on the thread, because an audio stream may not move between threads.
pub fn spawn<D: Device + 'static>(
    device: impl FnOnce() -> D + Send + 'static,
    locate: Box<dyn Locate>,
    mut report: impl FnMut(Report) + Send + 'static,
) -> Handle {
    let (tx, rx) = mpsc::channel::<Audio>();
    std::thread::Builder::new()
        .name("sound".into())
        .spawn(move || {
            let t0 = Instant::now();
            let now = || t0.elapsed().as_millis() as u64;
            let mut sound = Sound::new(device(), locate);
            loop {
                let rs = match rx.recv_timeout(STEP) {
                    Ok(a) => sound.apply(&a, now()),
                    Err(mpsc::RecvTimeoutError::Timeout) => sound.step(now()),
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                };
                rs.into_iter().for_each(&mut report);
            }
        })
        .expect("sound thread");
    Handle { tx }
}

/// Words for a file that cannot be opened, after the clip's name.
pub fn file_problem(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => "could not be played: the file is missing".into(),
        std::io::ErrorKind::PermissionDenied => "could not be played: the file cannot be read (permission)".into(),
        _ => format!("could not be played: the file cannot be read ({e})"),
    }
}

#[cfg(feature = "sound")]
pub use speakers::{Speakers, lengths};

/// The real output through rodio: the default device, as the engine does it.
#[cfg(feature = "sound")]
mod speakers {
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use rodio::{CpalErrorKind, Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source as _};

    use super::{Device, EXTENSIONS, Health, Output, Voice, file_problem};
    use crate::core::ClipInfo;

    /// How long between tries when there is no device.
    const RETRY: u64 = 2_000;

    /// The default output device. Every channel plays on it for now (channel 2 shares it with channel 1).
    pub struct Speakers {
        sink: Option<MixerDeviceSink>,
        /// Spotify's player, whose sound is one more source (feature `spotify`).
        #[cfg(feature = "spotify")]
        spotify: Option<Arc<spotify::Spotify>>,
        /// Set by the device's error callback when the device is gone.
        gone: Arc<Mutex<Option<String>>>,
        tried: Option<u64>,
        health: Health,
    }

    impl Default for Speakers {
        fn default() -> Self {
            Speakers {
                sink: None,
                #[cfg(feature = "spotify")]
                spotify: None,
                gone: Arc::default(),
                tried: None,
                health: Health { output: Output::Missing, error: None },
            }
        }
    }

    #[cfg(feature = "spotify")]
    impl Speakers {
        /// The default output, with Spotify tracks played through `sp`.
        pub fn with_spotify(sp: Arc<spotify::Spotify>) -> Speakers {
            Speakers { spotify: Some(sp), ..Speakers::default() }
        }
    }

    /// A Spotify track: the tapped sound of Spotify's player, while this voice has the player. It keeps where it
    /// is, so that it can load its track again there when another voice took the player meanwhile.
    #[cfg(feature = "spotify")]
    struct SpotifyVoice {
        player: Player,
        sp: Arc<spotify::Spotify>,
        uri: String,
        take: u64,
        /// The position at `since`, and whether it runs from then.
        pos: u64,
        since: Option<std::time::Instant>,
    }

    #[cfg(feature = "spotify")]
    impl SpotifyVoice {
        fn position(&self) -> u64 {
            self.pos + self.since.map_or(0, |t| t.elapsed().as_millis() as u64)
        }
    }

    #[cfg(feature = "spotify")]
    impl Voice for SpotifyVoice {
        fn gain(&mut self, g: f32) {
            self.player.set_volume(g);
        }
        fn pause(&mut self) {
            self.pos = self.position();
            self.since = None;
            self.player.pause();
            self.sp.pause_take(self.take);
        }
        fn play(&mut self) {
            match self.sp.resume_take(self.take, &self.uri, self.position()) {
                Ok(n) => self.take = n,
                Err(e) => eprintln!("sound: {} {e}", self.uri),
            }
            self.since = Some(std::time::Instant::now());
            self.player.play();
        }
        fn stop(&mut self) {
            self.player.stop();
            self.sp.stop_take(self.take);
        }
    }

    #[cfg(feature = "spotify")]
    impl Drop for SpotifyVoice {
        fn drop(&mut self) {
            self.sp.stop_take(self.take);
        }
    }

    impl Speakers {
        fn open_sink(&self) -> Result<MixerDeviceSink, String> {
            let g = self.gone.clone();
            let mut s = DeviceSinkBuilder::from_default_device()
                .map_err(|e| e.to_string())?
                .with_error_callback(move |e: rodio::CpalError| match e.kind() {
                    CpalErrorKind::DeviceNotAvailable | CpalErrorKind::HostUnavailable | CpalErrorKind::StreamInvalidated => {
                        *g.lock().unwrap_or_else(|p| p.into_inner()) = Some(e.to_string());
                    }
                    CpalErrorKind::Xrun => {}
                    _ => eprintln!("sound: {e}"),
                })
                .open_stream()
                .map_err(|e| e.to_string())?;
            s.log_on_drop(false);
            Ok(s)
        }

        fn set(&mut self, output: Output, error: Option<String>) -> Option<Health> {
            let error = error.or_else(|| if output == Output::Ok { None } else { self.health.error.clone() });
            let new = Health { output, error };
            (new != self.health).then(|| {
                self.health = new.clone();
                new
            })
        }
    }

    struct RodioVoice(Player);

    impl Voice for RodioVoice {
        fn gain(&mut self, g: f32) {
            self.0.set_volume(g);
        }
        fn pause(&mut self) {
            self.0.pause();
        }
        fn play(&mut self) {
            self.0.play();
        }
        fn stop(&mut self) {
            self.0.stop();
        }
    }

    impl Device for Speakers {
        fn open(&mut self, _channel: u32, path: &Path, from: u64) -> Result<Option<Box<dyn Voice>>, String> {
            // The file is checked even without a device, so a missing file shows before the match.
            let file = std::fs::File::open(path).map_err(|e| file_problem(&e))?;
            let mut dec = Decoder::try_from(file).map_err(|e| format!("could not be played: the file cannot be decoded ({e})"))?;
            let Some(sink) = &self.sink else { return Ok(None) };
            if from > 0 {
                if let Err(e) = dec.try_seek(Duration::from_millis(from)) {
                    eprintln!("sound: {}: cannot seek to {from} ms: {e}", path.display());
                }
            }
            let p = Player::connect_new(sink.mixer());
            p.set_volume(0.0);
            p.append(dec);
            Ok(Some(Box::new(RodioVoice(p))))
        }

        #[cfg(feature = "spotify")]
        fn open_spotify(&mut self, _channel: u32, uri: &str, from: u64) -> Result<Option<Box<dyn Voice>>, String> {
            let Some(sp) = &self.spotify else { return Err("could not be played: this server plays no Spotify".into()) };
            let Some(sink) = &self.sink else { return Ok(None) };
            let take = sp.take(uri, from)?;
            let p = Player::connect_new(sink.mixer());
            p.set_volume(0.0);
            p.append(spotify::PcmSource::new(sp.pcm()));
            let v = SpotifyVoice { player: p, sp: sp.clone(), uri: uri.to_string(), take, pos: from, since: Some(std::time::Instant::now()) };
            Ok(Some(Box::new(v)))
        }

        #[cfg(feature = "spotify")]
        fn cue_spotify(&mut self, uri: &str, from: u64) {
            if let Some(sp) = &self.spotify {
                sp.cue(uri, from);
            }
        }

        fn check(&mut self, now: u64) -> Option<Health> {
            let gone = self.gone.lock().unwrap_or_else(|p| p.into_inner()).take();
            if let Some(why) = gone {
                if self.sink.take().is_some() {
                    eprintln!("sound: the output device is gone ({why}); trying again every 2 s");
                    self.tried = Some(now);
                    return self.set(Output::Lost, Some(format!("The sound output stopped: {why}")));
                }
            }
            if self.sink.is_some() || self.tried.is_some_and(|t| now.saturating_sub(t) < RETRY) {
                return None;
            }
            self.tried = Some(now);
            match self.open_sink() {
                Ok(s) => {
                    eprintln!("sound: playing on the default output");
                    self.sink = Some(s);
                    self.set(Output::Ok, None)
                }
                // A lost device stays "lost" until it is back.
                Err(_) if self.health.output == Output::Lost => None,
                Err(e) => self.set(Output::Missing, Some(format!("No sound output: {e}"))),
            }
        }
    }

    /// Clips and their lengths in a folder and below it, read with the decoder (until the media scanner, #6).
    /// A file whose length cannot be read is left out.
    pub fn lengths(dir: &Path) -> BTreeMap<String, ClipInfo> {
        let mut found = BTreeMap::new();
        let mut todo = vec![dir.to_path_buf()];
        while let Some(d) = todo.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    todo.push(p);
                    continue;
                }
                let Some(ext) = p.extension().and_then(|x| x.to_str()) else { continue };
                if !EXTENSIONS.contains(&ext) {
                    continue;
                }
                let Ok(rel) = p.with_extension("").strip_prefix(dir).map(|r| r.to_string_lossy().replace('\\', "/")) else { continue };
                let length = std::fs::File::open(&p).ok().and_then(|f| Decoder::try_from(f).ok()).and_then(|d| d.total_duration());
                match length {
                    Some(l) => {
                        found.entry(rel).or_insert(ClipInfo { length: l.as_millis() as u64, title: None, artist: None });
                    }
                    None => eprintln!("media: {}: length unknown, left out", p.display()),
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// What the fake voices did: (voice number, what).
    type Log = Arc<Mutex<Vec<(usize, String)>>>;

    struct FakeVoice(usize, Log);
    impl Voice for FakeVoice {
        fn gain(&mut self, g: f32) {
            self.1.lock().unwrap().push((self.0, format!("gain {g:.2}")));
        }
        fn pause(&mut self) {
            self.1.lock().unwrap().push((self.0, "pause".into()));
        }
        fn play(&mut self) {
            self.1.lock().unwrap().push((self.0, "play".into()));
        }
        fn stop(&mut self) {
            self.1.lock().unwrap().push((self.0, "stop".into()));
        }
    }

    #[derive(Default)]
    struct FakeDevice {
        log: Log,
        voices: usize,
        /// Files that cannot be decoded.
        bad: Vec<PathBuf>,
        /// No output now.
        none: bool,
        /// The next health to report.
        health: Option<Health>,
    }
    impl Device for FakeDevice {
        fn open(&mut self, _channel: u32, path: &Path, _from: u64) -> Result<Option<Box<dyn Voice>>, String> {
            if self.bad.iter().any(|b| b == path) {
                return Err("could not be played: the file cannot be decoded".into());
            }
            if self.none {
                return Ok(None);
            }
            self.voices += 1;
            Ok(Some(Box::new(FakeVoice(self.voices, self.log.clone()))))
        }
        fn check(&mut self, _now: u64) -> Option<Health> {
            self.health.take()
        }
        fn open_spotify(&mut self, _channel: u32, uri: &str, from: u64) -> Result<Option<Box<dyn Voice>>, String> {
            if uri.ends_with(":bad") {
                return Err("could not be played: Spotify refused to stream it".into());
            }
            self.voices += 1;
            self.log.lock().unwrap().push((self.voices, format!("open {uri} {from}")));
            Ok(Some(Box::new(FakeVoice(self.voices, self.log.clone()))))
        }
        fn cue_spotify(&mut self, uri: &str, from: u64) {
            self.log.lock().unwrap().push((0, format!("cue {uri} {from}")));
        }
    }

    /// Every clip is `/media/clip.wav`, but `missing/…`.
    struct Fake;
    impl Locate for Fake {
        fn path(&self, clip: &str) -> Option<PathBuf> {
            (!clip.starts_with("missing/")).then(|| PathBuf::from(format!("/media/{clip}.wav")))
        }
    }

    /// With LINEAR curves, so the gains are the levels.
    fn sound() -> Sound<FakeDevice> {
        let mut s = Sound::new(FakeDevice::default(), Box::new(Fake));
        for channel in [1, 2] {
            s.apply(&Audio::Curve { channel, curve: Curve::Linear }, 0);
        }
        s
    }
    fn at(layer: u32) -> Addr {
        Addr { channel: 1, layer: Some(layer) }
    }
    fn start(layer: u32, clip: &str, fade_in: u64) -> Audio {
        Audio::Start { lane: at(layer), clip: clip.into(), from: 0, fade_in }
    }
    /// The last thing voice `v` was told, and clear the log.
    fn last(s: &Sound<FakeDevice>, v: usize) -> String {
        let mut log = s.device.log.lock().unwrap();
        let r = log.iter().rev().find(|(n, _)| *n == v).map(|(_, w)| w.clone()).unwrap_or_default();
        log.clear();
        r
    }
    fn said(s: &Sound<FakeDevice>, v: usize, what: &str) -> bool {
        s.device.log.lock().unwrap().iter().any(|(n, w)| *n == v && w == what)
    }

    #[test]
    fn a_fade_in_is_a_ramp() {
        let mut s = sound();
        assert!(s.apply(&start(60, "goals/a", 1000), 0).is_empty());
        assert_eq!(last(&s, 1), "gain 0.00");
        s.step(250);
        assert_eq!(last(&s, 1), "gain 0.25");
        s.step(500);
        assert_eq!(last(&s, 1), "gain 0.50");
        s.step(2000);
        assert_eq!(last(&s, 1), "gain 1.00");
    }

    #[test]
    fn the_curve_maps_every_level_and_each_fade_step() {
        // SQUARE by default.
        let mut s = Sound::new(FakeDevice::default(), Box::new(Fake));
        s.apply(&start(20, "pause/p", 1000), 0);
        s.step(500);
        assert_eq!(last(&s, 1), "gain 0.25", "half way through the fade is a quarter");
        s.apply(&Audio::Level { target: Addr { channel: 1, layer: None }, prop: MixerProp::Duck, level: 0.5, ms: 0 }, 1000);
        s.apply(&Audio::Level { target: Addr { channel: 1, layer: None }, prop: MixerProp::MasterVolume, level: 2.0, ms: 0 }, 1000);
        assert_eq!(last(&s, 1), "gain 1.00", "0.5² × 2.0²");
        // LOG: the levels' dB add up.
        s.apply(&Audio::Curve { channel: 1, curve: Curve::Log }, 1000);
        s.apply(&Audio::Level { target: Addr { channel: 1, layer: None }, prop: MixerProp::MasterVolume, level: 0.9, ms: 0 }, 1000);
        assert_eq!(last(&s, 1), "gain 0.02", "-30 dB and -6 dB");
        s.apply(&Audio::Level { target: Addr { channel: 1, layer: None }, prop: MixerProp::Duck, level: 0.0, ms: 0 }, 1000);
        assert_eq!(last(&s, 1), "gain 0.00", "0 is silence");
    }

    #[test]
    fn a_start_without_a_fade_is_at_full_gain() {
        let mut s = sound();
        s.apply(&start(60, "goals/a", 0), 0);
        assert_eq!(last(&s, 1), "gain 1.00");
    }

    #[test]
    fn duck_volume_and_master_multiply() {
        let mut s = sound();
        s.apply(&start(20, "pause/p", 0), 0);
        s.apply(&Audio::Level { target: Addr { channel: 1, layer: None }, prop: MixerProp::Duck, level: 0.5, ms: 0 }, 0);
        s.apply(&Audio::Level { target: at(20), prop: MixerProp::Volume, level: 0.5, ms: 0 }, 0);
        s.apply(&Audio::Level { target: Addr { channel: 1, layer: None }, prop: MixerProp::MasterVolume, level: 0.8, ms: 0 }, 0);
        assert_eq!(last(&s, 1), "gain 0.20");
        // The duck comes back over 1 s.
        s.apply(&Audio::Level { target: Addr { channel: 1, layer: None }, prop: MixerProp::Duck, level: 1.0, ms: 1000 }, 100);
        s.step(600);
        assert_eq!(last(&s, 1), "gain 0.30");
        // A lane volume set before its song starts still counts.
        s.apply(&Audio::Level { target: at(60), prop: MixerProp::Volume, level: 0.5, ms: 0 }, 2000);
        s.apply(&start(60, "goals/a", 0), 2000);
        assert_eq!(last(&s, 2), "gain 0.40");
        // Another channel is not ducked.
        s.apply(&Audio::Start { lane: Addr { channel: 2, layer: Some(10) }, clip: "sfx/x".into(), from: 0, fade_in: 0 }, 2000);
        assert_eq!(last(&s, 3), "gain 1.00");
    }

    #[test]
    fn a_covered_lane_fades_then_pauses_and_comes_back() {
        let mut s = sound();
        s.apply(&start(20, "pause/p", 0), 0);
        s.apply(&Audio::Pause { lane: at(20), fade: 800 }, 1000);
        s.step(1400);
        assert_eq!(last(&s, 1), "gain 0.50", "half way down, still playing");
        s.step(1800);
        assert!(said(&s, 1, "pause"), "paused once silent");
        last(&s, 1);
        s.step(1900);
        assert!(!said(&s, 1, "pause"), "paused only once");
        s.apply(&Audio::Resume { lane: at(20), fade_in: 800 }, 3000);
        assert!(said(&s, 1, "play"));
        s.step(3400);
        assert_eq!(last(&s, 1), "gain 0.50");
    }

    #[test]
    fn a_resume_during_the_fade_out_turns_it_round() {
        let mut s = sound();
        s.apply(&start(20, "pause/p", 0), 0);
        s.apply(&Audio::Pause { lane: at(20), fade: 1000 }, 0);
        s.step(500);
        s.apply(&Audio::Resume { lane: at(20), fade_in: 1000 }, 500);
        assert!(!said(&s, 1, "pause") && !said(&s, 1, "play"));
        s.step(1000);
        assert_eq!(last(&s, 1), "gain 0.75", "from 0.5 back up, no jump");
    }

    #[test]
    fn a_stopped_song_fades_out_while_the_next_starts() {
        let mut s = sound();
        s.apply(&start(60, "goals/a", 0), 0);
        s.apply(&Audio::Stop { lane: at(60), fade: 1000 }, 0);
        s.apply(&start(60, "goals/b", 0), 0);
        s.step(500);
        let log = s.device.log.lock().unwrap().clone();
        assert!(log.contains(&(1, "gain 0.50".into())) && log.contains(&(2, "gain 1.00".into())), "{log:?}");
        s.step(1000);
        assert!(said(&s, 1, "stop") && !said(&s, 2, "stop"));
        // A stop without a fade stops at once.
        s.apply(&Audio::Stop { lane: at(60), fade: 0 }, 2000);
        assert!(said(&s, 2, "stop"));
    }

    #[test]
    fn a_song_that_cannot_play_is_reported() {
        let mut s = sound();
        s.device.bad.push(PathBuf::from("/media/goals/bad.wav"));
        let r = s.apply(&start(60, "missing/x", 0), 0);
        assert!(matches!(&r[..], [Report::Failed { lane, error }] if *lane == at(60) && error.contains("no such file")), "{r:?}");
        let r = s.apply(&start(60, "goals/bad", 0), 0);
        assert!(matches!(&r[..], [Report::Failed { error, .. }] if error.contains("decoded")), "{r:?}");
        // With no output, a good file is no failure: the hub replays it when the output is back.
        s.device.none = true;
        assert!(s.apply(&start(60, "goals/a", 0), 0).is_empty());
    }

    #[test]
    fn a_lost_output_drops_the_voices_and_is_reported() {
        let mut s = sound();
        s.apply(&start(60, "goals/a", 0), 0);
        let lost = Health { output: Output::Lost, error: Some("gone".into()) };
        s.device.health = Some(lost.clone());
        assert_eq!(s.step(10), [Report::Output(lost)]);
        last(&s, 1);
        s.step(20);
        assert_eq!(last(&s, 1), "", "the voice is gone");
    }

    #[test]
    fn the_folder_finds_the_first_file_and_stays_inside() {
        let dir = std::env::temp_dir().join(format!("rcp-folder-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("goals")).unwrap();
        std::fs::write(dir.join("goals/a.wav"), b"").unwrap();
        std::fs::write(dir.join("goals/a.flac"), b"").unwrap();
        let f = Folder(dir.clone());
        assert_eq!(f.path("goals/a"), Some(dir.join("goals/a.flac")));
        assert_eq!(f.path("goals/b"), None);
        assert_eq!(f.path("../goals/a"), None);
        assert_eq!(f.path("/etc/passwd"), None);
        std::fs::remove_dir_all(dir).unwrap();
    }

    const SA: &str = "spotify:track:a";
    const SB: &str = "spotify:track:b";

    #[test]
    fn a_spotify_track_waits_for_the_one_that_fades_out() {
        let mut s = sound();
        s.apply(&start(20, SA, 0), 0);
        assert!(said(&s, 1, &format!("open {SA} 0")));
        // The dip: lane 20 fades out over 500 ms, then lane 60's track takes the player.
        s.apply(&Audio::Pause { lane: at(20), fade: 500 }, 1000);
        s.apply(&Audio::Start { lane: at(60), clip: SB.into(), from: 0, fade_in: 500 }, 1000);
        s.step(1250);
        assert_eq!(s.device.voices, 1, "not yet: lane 20 still sounds");
        s.step(1500);
        assert!(said(&s, 1, "pause") && said(&s, 2, &format!("open {SB} 0")));
        last(&s, 2);
        s.step(1750);
        assert_eq!(last(&s, 2), "gain 0.50", "then it fades in");
        // When lane 60 ends, lane 20 comes back (its voice loads its track again where it was).
        s.apply(&Audio::Stop { lane: at(60), fade: 0 }, 3000);
        s.apply(&Audio::Resume { lane: at(20), fade_in: 800 }, 3000);
        assert!(said(&s, 1, "play"));
    }

    #[test]
    fn a_spotify_resume_waits_too() {
        let mut s = sound();
        s.apply(&start(20, SA, 0), 0);
        s.apply(&Audio::Pause { lane: at(20), fade: 0 }, 0);
        s.apply(&start(60, SB, 0), 100);
        s.apply(&Audio::Stop { lane: at(60), fade: 1000 }, 1000);
        s.apply(&Audio::Resume { lane: at(20), fade_in: 800 }, 1000);
        last(&s, 1);
        s.step(1500);
        assert!(!said(&s, 1, "play"), "lane 60 still fades out");
        s.step(2000);
        assert!(said(&s, 1, "play") && said(&s, 2, "stop"));
    }

    #[test]
    fn the_hot_cue_loads_when_no_spotify_track_sounds() {
        let mut s = sound();
        s.apply(&start(20, SA, 0), 0);
        s.apply(&Audio::Cue { lane: at(60), clip: SB.into(), from: 24_000 }, 0);
        assert!(!said(&s, 0, &format!("cue {SB} 24000")), "lane 20's track has the player");
        s.apply(&Audio::Stop { lane: at(20), fade: 0 }, 1000);
        assert!(said(&s, 0, &format!("cue {SB} 24000")));
        last(&s, 0);
        s.step(1100);
        assert!(!said(&s, 0, &format!("cue {SB} 24000")), "loaded once");
        s.apply(&Audio::Start { lane: at(60), clip: SB.into(), from: 24_000, fade_in: 0 }, 2000);
        s.apply(&Audio::Stop { lane: at(60), fade: 0 }, 3000);
        assert!(!said(&s, 0, &format!("cue {SB} 24000")), "a cue starts once");
    }

    #[test]
    fn a_spotify_track_that_cannot_play_is_reported() {
        let mut s = sound();
        let r = s.apply(&start(60, "spotify:track:bad", 0), 0);
        assert!(matches!(&r[..], [Report::Failed { lane, error }] if *lane == at(60) && error.contains("refused")), "{r:?}");
        // Without Spotify in the device, every Spotify track fails.
        struct NoSpotify;
        impl Device for NoSpotify {
            fn open(&mut self, _: u32, _: &Path, _: u64) -> Result<Option<Box<dyn Voice>>, String> {
                Ok(None)
            }
            fn check(&mut self, _: u64) -> Option<Health> {
                None
            }
        }
        let r = Sound::new(NoSpotify, Box::new(Fake)).apply(&start(60, SA, 0), 0);
        assert!(matches!(&r[..], [Report::Failed { error, .. }] if error.contains("no Spotify")), "{r:?}");
    }
}
