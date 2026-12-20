//! The sound edge: carries out the core's [`Audio`] instructions. One voice per lane; all lanes of a channel go
//! to one output, mixed. Fades, pause and resume, duck, lane volume and master volume are levels; each moves in a
//! straight line, and the voice works out its gain for every sample ([`Gain`]): each level mapped to a gain through
//! the channel's [`Curve`], the gains multiplied. So a fade, a MIX crossfade or a duck is a smooth ramp with no
//! steps in it. A level set without a time still moves, over 5 ms, so it does not click.
//!
//! The timing comes from the audio: each voice counts the samples it played, and the playing lanes' positions go
//! back as [`Report::Position`] (with the file's real length) and a song whose sound ran out as [`Report::Ended`],
//! so the core ends songs on their real end. A Spotify voice counts from its first sound after a start or a
//! resume, so Spotify's start delay is not counted as played.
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

/// Clip names to files: the media scanner's index (`MediaIndex`), or [`Folder`] without it.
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
    /// Move the voice's levels: each from where the voice has it (the first time, from its `from`) to its `to` over
    /// its `ms`, sample by sample.
    fn levels(&mut self, l: &Levels);
    fn pause(&mut self);
    fn play(&mut self);
    fn stop(&mut self);
    /// What the voice played: where it is in the song, from the samples played.
    fn heard(&self) -> Heard;
}

/// Where a voice is, from the samples it played.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Heard {
    /// The position in the song, ms; none when the voice cannot tell.
    pub position: Option<u64>,
    /// The file's real length, ms, when the decoder knows it.
    pub length: Option<u64>,
    /// The song's sound has run out: all of it was played.
    pub ended: bool,
}

/// The sound output: opens clips as voices and says how the device is.
pub trait Device {
    /// A voice for the file, from `from` ms, silent until its first levels. `Ok(None)`: the file is good but there is no output now.
    /// The error is words for the operator.
    fn open(&mut self, channel: u32, path: &Path, from: u64) -> Result<Option<Box<dyn Voice>>, String>;
    /// Called every few ms: the output's health when it changed. Voices are gone once it is not `ok`.
    fn check(&mut self, now: u64) -> Option<Health>;
    /// A voice for a Spotify track from `from` ms, silent until its first levels: it takes Spotify's one player. A voice that lost the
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

/// What goes back to the hub. `take` counts the lane's `Audio::Start`s, as the hub does, so a report about a song
/// that has been replaced since is known for what it is.
#[derive(Clone, Debug, PartialEq)]
pub enum Report {
    /// The song in this lane cannot play; the core ends it `FAILED`.
    Failed { lane: Addr, error: String },
    /// The output changed (one output for every channel for now).
    Output(Health),
    /// Where the lane's playing song is (every [`REPORT`] ms), and the file's real length when known.
    Position { lane: Addr, take: u64, ms: u64, length: Option<u64> },
    /// The lane's song played to its end.
    Ended { lane: Addr, take: u64 },
}

/// How often the playing lanes' positions go back, in ms.
pub const REPORT: u64 = 250;

/// A voice is paused or stopped this long after its fade is over, by the clock here: the voice's own ramp starts
/// when the output next asks it for sound, a little later.
pub const GRACE: u64 = 50;

/// A level that changes "at once" moves over this many ms, so it does not click.
pub const DECLICK_MS: u64 = 5;

/// One level's move: from `from` (where it is now) to `to` over `ms`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    pub from: f32,
    pub to: f32,
    pub ms: u64,
}

impl Move {
    pub fn at(level: f32) -> Move {
        Move { from: level, to: level, ms: 0 }
    }
}

/// What makes a voice's gain: four levels, each mapped through the channel's curve, the gains multiplied.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Levels {
    pub curve: Curve,
    /// The voice's own fade (in, out, pause, resume): 0 to 1.
    pub fade: Move,
    /// The lane's volume.
    pub volume: Move,
    pub duck: Move,
    pub master: Move,
}

impl Levels {
    fn moves(&self) -> [Move; 4] {
        [self.fade, self.volume, self.duck, self.master]
    }
}

/// One level as it moves, a step per frame.
#[derive(Clone, Copy, Debug, Default)]
struct Slide {
    level: f64,
    step: f64,
    to: f64,
    left: u64,
}

/// A voice's gain, frame by frame (a frame is one sample of each channel): each level moves evenly towards its
/// target a step per frame, and the gain is worked out again from the levels at every frame while one moves. So a
/// ramp has no steps but the frames' own. Silent until [`Gain::set`].
#[derive(Clone, Debug, Default)]
pub struct Gain {
    slides: [Slide; 4],
    curve: Curve,
    gain: f32,
    moving: bool,
    set: bool,
}

impl Gain {
    /// New targets: each level moves from where it is to its `to` over its `ms` (the first time from its `from`), at
    /// `rate` frames a second. A level that changes moves over [`DECLICK_MS`] at least.
    pub fn set(&mut self, l: &Levels, rate: u32) {
        let first = !self.set;
        for (s, m) in self.slides.iter_mut().zip(l.moves()) {
            if first {
                s.level = m.from as f64;
            }
            s.to = m.to as f64;
            let mut n = m.ms * rate as u64 / 1000;
            if s.to != s.level {
                n = n.max(DECLICK_MS * rate as u64 / 1000).max(1);
            }
            s.left = n;
            s.step = if n == 0 { 0.0 } else { (s.to - s.level) / n as f64 };
            if n == 0 {
                s.level = s.to;
            }
        }
        self.curve = l.curve;
        self.set = true;
        self.update();
    }

    /// The gain for this frame; the levels move on one step.
    pub fn frame(&mut self) -> f32 {
        let g = self.gain;
        if self.moving {
            for s in &mut self.slides {
                if s.left > 0 {
                    s.left -= 1;
                    s.level = if s.left == 0 { s.to } else { s.level + s.step };
                }
            }
            self.update();
        }
        g
    }

    fn update(&mut self) {
        let c = self.curve;
        self.gain = if self.set { self.slides.iter().map(|s| c.gain(s.level)).product::<f64>() as f32 } else { 0.0 };
        self.moving = self.slides.iter().any(|s| s.left > 0);
    }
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
    /// Over, with [`GRACE`] after a fade that takes time.
    fn over(&self, now: u64) -> bool {
        now.saturating_sub(self.t0) >= self.ms + if self.ms > 0 { GRACE } else { 0 }
    }
    fn mv(&self, now: u64) -> Move {
        Move { from: self.value(now), to: self.to, ms: (self.t0 + self.ms).saturating_sub(now) }
    }
    /// Where it is going and when it gets there: what a voice was told.
    fn plan(&self) -> (f32, u64) {
        (self.to, self.t0 + self.ms)
    }
}

/// What a voice was last told of its levels.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan(Curve, [(f32, u64); 4]);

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
    /// The levels it was told last.
    plan: Option<Plan>,
    /// Its end went back to the hub.
    told_end: bool,
}

impl Playing {
    fn new(voice: Box<dyn Voice>, fade: Ramp, then: Then, paused: bool, spotify: bool) -> Playing {
        Playing { voice, fade, then, paused, spotify, wait: None, plan: None, told_end: false }
    }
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
    /// The `Audio::Start`s this lane was told: the song in `now` is the `take`-th.
    take: u64,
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
    /// When the positions last went back.
    reported: Option<u64>,
}

impl<D: Device> Sound<D> {
    pub fn new(device: D, locate: Box<dyn Locate>) -> Sound<D> {
        Sound { device, locate, lanes: HashMap::new(), channels: HashMap::new(), hot: None, up: true, reported: None }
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
                self.lanes.entry(lane).or_default().now = Some(Playing::new(voice, fade, then, paused, true));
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
                l.take += 1;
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
                        self.lanes.get_mut(lane).expect("lane").now = Some(Playing::new(voice, fade, Then::Play, false, false));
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
        let report = self.reported.is_none_or(|t| now.saturating_sub(t) >= REPORT);
        if report {
            self.reported = Some(now);
        }
        for (a, l) in self.lanes.iter_mut() {
            let ch = self.channels.get(&a.channel);
            let curve = ch.map_or(Curve::default(), |c| c.curve);
            let one = Ramp::at(1.0);
            let (duck, master) = ch.map_or((one, one), |c| (c.duck, c.master));
            let volume = l.volume.unwrap_or(one);
            for p in l.now.iter_mut().chain(l.leaving.iter_mut()) {
                // A voice hears of its levels when where they go changes; it ramps them itself.
                let plan = Plan(curve, [p.fade.plan(), volume.plan(), duck.plan(), master.plan()]);
                if p.plan != Some(plan) {
                    // A new voice starts silent, so even a start at once is a short ramp up (the declick).
                    let mut fade = p.fade.mv(now);
                    if p.plan.replace(plan).is_none() {
                        fade.from = 0.0;
                    }
                    p.voice.levels(&Levels { curve, fade, volume: volume.mv(now), duck: duck.mv(now), master: master.mv(now) });
                }
                if p.fade.over(now) && p.then == Then::Pause && !p.paused {
                    p.voice.pause();
                    p.paused = true;
                }
            }
            l.leaving.retain_mut(|p| {
                let done = p.fade.over(now);
                if done {
                    p.voice.stop();
                }
                !done
            });
            // The timing, from what the playing voice played.
            if let Some(p) = l.now.as_mut().filter(|p| p.then == Then::Play && !p.paused && p.wait.is_none()) {
                let h = p.voice.heard();
                if h.ended {
                    if !std::mem::replace(&mut p.told_end, true) {
                        reports.push(Report::Ended { lane: *a, take: l.take });
                    }
                } else if let Some(ms) = h.position.filter(|_| report) {
                    reports.push(Report::Position { lane: *a, take: l.take, ms, length: h.length });
                }
            }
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
pub use speakers::{Ctl, Mixed, Speakers};

/// The real output through rodio: the default device, as the engine does it.
#[cfg(feature = "sound")]
mod speakers {
    use std::path::Path;
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use rodio::{CpalErrorKind, Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Sample, Source};

    use super::{Device, Gain, Health, Heard, Levels, Output, Voice, file_problem};

    /// Between a voice and its source on the output's thread.
    #[derive(Default)]
    pub struct Ctl {
        /// New levels for the source to take.
        levels: Mutex<Option<Levels>>,
        /// The time played, in ns (frames over the rate).
        played: AtomicU64,
        /// The source ran out: its song played to the end.
        ended: AtomicBool,
        /// Not counting until the first sound (a Spotify voice after a start or a resume).
        gate: AtomicBool,
    }

    impl Ctl {
        pub fn set(&self, l: &Levels) {
            *self.levels.lock().unwrap_or_else(|p| p.into_inner()) = Some(*l);
        }
        /// The ms played.
        pub fn played(&self) -> u64 {
            self.played.load(Ordering::Relaxed) / 1_000_000
        }
        pub fn ended(&self) -> bool {
            self.ended.load(Ordering::Relaxed)
        }
        /// Count again only from the next sound.
        pub fn gate(&self) {
            self.gate.store(true, Ordering::Relaxed);
        }
    }

    /// Quieter than this is no sound yet, for the gate (−80 dBFS).
    const SOUND: Sample = 1e-4;
    /// How often, in frames, the source looks for new levels.
    const POLL: u16 = 32;

    /// A source with its voice's gain applied to every sample ([`Gain`]), counting the time it played.
    pub struct Mixed<S> {
        inner: S,
        ctl: Arc<Ctl>,
        gain: Gain,
        /// This frame's gain, and how many of its samples are still to come.
        g: f32,
        left: u16,
        poll: u16,
        played: u64,
    }

    impl<S: Source> Mixed<S> {
        pub fn new(inner: S, ctl: Arc<Ctl>) -> Mixed<S> {
            Mixed { inner, ctl, gain: Gain::default(), g: 0.0, left: 0, poll: 0, played: 0 }
        }
    }

    impl<S: Source> Iterator for Mixed<S> {
        type Item = Sample;
        fn next(&mut self) -> Option<Sample> {
            let Some(x) = self.inner.next() else {
                self.ctl.ended.store(true, Ordering::Relaxed);
                return None;
            };
            if self.left == 0 {
                // A new frame.
                let rate = self.inner.sample_rate().get();
                if self.poll == 0 {
                    self.poll = POLL;
                    if let Ok(mut l) = self.ctl.levels.try_lock() {
                        if let Some(l) = l.take() {
                            self.gain.set(&l, rate);
                        }
                    }
                }
                self.poll -= 1;
                self.g = self.gain.frame();
                self.left = self.inner.channels().get();
                if self.ctl.gate.load(Ordering::Relaxed) && x.abs() > SOUND {
                    self.ctl.gate.store(false, Ordering::Relaxed);
                }
                if !self.ctl.gate.load(Ordering::Relaxed) {
                    self.played += 1_000_000_000 / rate as u64;
                    self.ctl.played.store(self.played, Ordering::Relaxed);
                }
            }
            self.left -= 1;
            Some(x * self.g)
        }
    }

    impl<S: Source> Source for Mixed<S> {
        fn current_span_len(&self) -> Option<usize> {
            self.inner.current_span_len()
        }
        fn channels(&self) -> rodio::ChannelCount {
            self.inner.channels()
        }
        fn sample_rate(&self) -> rodio::SampleRate {
            self.inner.sample_rate()
        }
        fn total_duration(&self) -> Option<Duration> {
            self.inner.total_duration()
        }
    }

    /// A player that waits, paused, for its voice's first levels, so the song starts at the gain it should.
    struct Run {
        player: Player,
        ctl: Arc<Ctl>,
        started: bool,
        playing: bool,
    }

    impl Run {
        fn new<S: Source + Send + 'static>(sink: &MixerDeviceSink, source: S, ctl: Arc<Ctl>) -> Run {
            let player = Player::connect_new(sink.mixer());
            player.pause();
            player.append(Mixed::new(source, ctl.clone()));
            Run { player, ctl, started: false, playing: true }
        }
        fn levels(&mut self, l: &Levels) {
            self.ctl.set(l);
            if !std::mem::replace(&mut self.started, true) && self.playing {
                self.player.play();
            }
        }
        fn pause(&mut self) {
            self.playing = false;
            self.player.pause();
        }
        fn play(&mut self) {
            self.playing = true;
            if self.started {
                self.player.play();
            }
        }
    }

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
    /// is (from the samples played, counted from the first sound after each start or resume, so the player's
    /// delay is not counted), so that it can load its track again there when another voice took the player.
    #[cfg(feature = "spotify")]
    struct SpotifyVoice {
        run: Run,
        sp: Arc<spotify::Spotify>,
        uri: String,
        take: u64,
        from: u64,
    }

    #[cfg(feature = "spotify")]
    impl SpotifyVoice {
        fn position(&self) -> u64 {
            self.from + self.run.ctl.played()
        }
    }

    #[cfg(feature = "spotify")]
    impl Voice for SpotifyVoice {
        fn levels(&mut self, l: &Levels) {
            self.run.levels(l);
        }
        fn pause(&mut self) {
            self.run.pause();
            self.sp.pause_take(self.take);
        }
        fn play(&mut self) {
            match self.sp.resume_take(self.take, &self.uri, self.position()) {
                Ok(n) => self.take = n,
                Err(e) => eprintln!("sound: {} {e}", self.uri),
            }
            self.run.ctl.gate();
            self.run.play();
        }
        fn stop(&mut self) {
            self.run.player.stop();
            self.sp.stop_take(self.take);
        }
        fn heard(&self) -> Heard {
            Heard { position: Some(self.position()), length: None, ended: false }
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

    /// A file.
    struct RodioVoice {
        run: Run,
        from: u64,
        length: Option<u64>,
    }

    impl Voice for RodioVoice {
        fn levels(&mut self, l: &Levels) {
            self.run.levels(l);
        }
        fn pause(&mut self) {
            self.run.pause();
        }
        fn play(&mut self) {
            self.run.play();
        }
        fn stop(&mut self) {
            self.run.player.stop();
        }
        fn heard(&self) -> Heard {
            Heard { position: Some(self.from + self.run.ctl.played()), length: self.length, ended: self.run.ctl.ended() }
        }
    }

    impl Device for Speakers {
        fn open(&mut self, _channel: u32, path: &Path, from: u64) -> Result<Option<Box<dyn Voice>>, String> {
            // The file is checked even without a device, so a missing file shows before the match.
            let file = std::fs::File::open(path).map_err(|e| file_problem(&e))?;
            let mut dec = Decoder::try_from(file).map_err(|e| format!("could not be played: the file cannot be decoded ({e})"))?;
            let Some(sink) = &self.sink else { return Ok(None) };
            let length = dec.total_duration().map(|d| d.as_millis() as u64);
            if from > 0 {
                if let Err(e) = dec.try_seek(Duration::from_millis(from)) {
                    eprintln!("sound: {}: cannot seek to {from} ms: {e}", path.display());
                }
            }
            Ok(Some(Box::new(RodioVoice { run: Run::new(sink, dec, Arc::default()), from, length })))
        }

        #[cfg(feature = "spotify")]
        fn open_spotify(&mut self, _channel: u32, uri: &str, from: u64) -> Result<Option<Box<dyn Voice>>, String> {
            let Some(sp) = &self.spotify else { return Err("could not be played: this server plays no Spotify".into()) };
            let Some(sink) = &self.sink else { return Ok(None) };
            let take = sp.take(uri, from)?;
            let ctl = Arc::new(Ctl::default());
            ctl.gate();
            let run = Run::new(sink, spotify::PcmSource::new(sp.pcm()), ctl);
            Ok(Some(Box::new(SpotifyVoice { run, sp: sp.clone(), uri: uri.to_string(), take, from })))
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
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use super::*;

    /// What the fake voices did: (voice number, what).
    type Log = Arc<Mutex<Vec<(usize, String)>>>;
    /// Each fake voice's gain at 1000 frames a second (a frame a ms), and the ms it is at.
    type Gains = Arc<Mutex<HashMap<usize, (Gain, u64)>>>;

    /// Move voice `v`'s gain on to `now`: a frame per ms.
    fn catch_up(gains: &Gains, v: usize, now: u64) -> f32 {
        let mut g = gains.lock().unwrap();
        let (gain, at) = g.entry(v).or_default();
        while *at < now {
            gain.frame();
            *at += 1;
        }
        *at = (*at).max(now);
        gain.clone().frame()
    }

    struct FakeVoice {
        n: usize,
        log: Log,
        gains: Gains,
        clock: Arc<Mutex<u64>>,
        heard: Arc<Mutex<HashMap<usize, Heard>>>,
    }
    impl Voice for FakeVoice {
        fn levels(&mut self, l: &Levels) {
            let now = *self.clock.lock().unwrap();
            catch_up(&self.gains, self.n, now);
            self.gains.lock().unwrap().get_mut(&self.n).unwrap().0.set(l, 1000);
            self.log.lock().unwrap().push((self.n, "levels".into()));
        }
        fn pause(&mut self) {
            self.log.lock().unwrap().push((self.n, "pause".into()));
        }
        fn play(&mut self) {
            self.log.lock().unwrap().push((self.n, "play".into()));
        }
        fn stop(&mut self) {
            self.log.lock().unwrap().push((self.n, "stop".into()));
        }
        fn heard(&self) -> Heard {
            self.heard.lock().unwrap().get(&self.n).copied().unwrap_or_default()
        }
    }

    #[derive(Default)]
    struct FakeDevice {
        log: Log,
        gains: Gains,
        /// The time `check` last had, which is when a voice is told its levels.
        clock: Arc<Mutex<u64>>,
        /// What each voice says it played.
        heard: Arc<Mutex<HashMap<usize, Heard>>>,
        voices: usize,
        /// Files that cannot be decoded.
        bad: Vec<PathBuf>,
        /// No output now.
        none: bool,
        /// The next health to report.
        health: Option<Health>,
    }
    impl FakeDevice {
        fn voice(&mut self) -> Box<dyn Voice> {
            self.voices += 1;
            let (log, gains, clock, heard) = (self.log.clone(), self.gains.clone(), self.clock.clone(), self.heard.clone());
            Box::new(FakeVoice { n: self.voices, log, gains, clock, heard })
        }
    }
    impl Device for FakeDevice {
        fn open(&mut self, _channel: u32, path: &Path, _from: u64) -> Result<Option<Box<dyn Voice>>, String> {
            if self.bad.iter().any(|b| b == path) {
                return Err("could not be played: the file cannot be decoded".into());
            }
            if self.none {
                return Ok(None);
            }
            Ok(Some(self.voice()))
        }
        fn check(&mut self, now: u64) -> Option<Health> {
            *self.clock.lock().unwrap() = now;
            self.health.take()
        }
        fn open_spotify(&mut self, _channel: u32, uri: &str, from: u64) -> Result<Option<Box<dyn Voice>>, String> {
            if uri.ends_with(":bad") {
                return Err("could not be played: Spotify refused to stream it".into());
            }
            let v = self.voice();
            self.log.lock().unwrap().push((self.voices, format!("open {uri} {from}")));
            Ok(Some(v))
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
    /// Voice `v`'s gain at `now`, as its samples have it.
    fn gain(s: &Sound<FakeDevice>, v: usize, now: u64) -> String {
        format!("gain {:.2}", catch_up(&s.device.gains, v, now))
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
    fn channel() -> Addr {
        Addr { channel: 1, layer: None }
    }

    /// Requirements: RP-19.
    #[test]
    fn a_fade_in_is_a_ramp() {
        let mut s = sound();
        assert!(s.apply(&start(60, "goals/a", 1000), 0).is_empty());
        assert_eq!(gain(&s, 1, 0), "gain 0.00");
        assert_eq!(gain(&s, 1, 250), "gain 0.25");
        assert_eq!(gain(&s, 1, 500), "gain 0.50");
        last(&s, 1);
        s.step(500);
        assert_eq!(last(&s, 1), "", "the voice ramps on its own: nothing more to tell it");
        assert_eq!(gain(&s, 1, 2000), "gain 1.00");
    }

    /// Requirements: RP-20.
    #[test]
    fn the_curve_maps_every_level_and_each_fade_step() {
        // SQUARE by default.
        let mut s = Sound::new(FakeDevice::default(), Box::new(Fake));
        s.apply(&start(20, "pause/p", 1000), 0);
        assert_eq!(gain(&s, 1, 500), "gain 0.25", "half way through the fade is a quarter");
        s.apply(&Audio::Level { target: channel(), prop: MixerProp::Duck, level: 0.5, ms: 0 }, 1000);
        s.apply(&Audio::Level { target: channel(), prop: MixerProp::MasterVolume, level: 2.0, ms: 0 }, 1000);
        assert_eq!(gain(&s, 1, 1010), "gain 1.00", "0.5² × 2.0²");
        // LOG: the levels' dB add up.
        s.apply(&Audio::Curve { channel: 1, curve: Curve::Log }, 1010);
        s.apply(&Audio::Level { target: channel(), prop: MixerProp::MasterVolume, level: 0.9, ms: 0 }, 1010);
        assert_eq!(gain(&s, 1, 1020), "gain 0.02", "-30 dB and -6 dB");
        s.apply(&Audio::Level { target: channel(), prop: MixerProp::Duck, level: 0.0, ms: 0 }, 1020);
        assert_eq!(gain(&s, 1, 1030), "gain 0.00", "0 is silence");
    }

    /// Requirements: RP-19.
    #[test]
    fn a_start_without_a_fade_is_at_full_gain_after_the_declick() {
        let mut s = sound();
        s.apply(&start(60, "goals/a", 0), 0);
        assert_eq!(gain(&s, 1, 2), "gain 0.40", "5 ms up, not a jump");
        assert_eq!(gain(&s, 1, DECLICK_MS), "gain 1.00");
    }

    /// Requirements: RP-19.
    #[test]
    fn duck_volume_and_master_multiply() {
        let mut s = sound();
        s.apply(&start(20, "pause/p", 0), 0);
        s.apply(&Audio::Level { target: channel(), prop: MixerProp::Duck, level: 0.5, ms: 0 }, 0);
        s.apply(&Audio::Level { target: at(20), prop: MixerProp::Volume, level: 0.5, ms: 0 }, 0);
        s.apply(&Audio::Level { target: channel(), prop: MixerProp::MasterVolume, level: 0.8, ms: 0 }, 0);
        assert_eq!(gain(&s, 1, 10), "gain 0.20");
        // The duck comes back over 1 s.
        s.apply(&Audio::Level { target: channel(), prop: MixerProp::Duck, level: 1.0, ms: 1000 }, 100);
        assert_eq!(gain(&s, 1, 600), "gain 0.30");
        // A lane volume set before its song starts still counts.
        s.apply(&Audio::Level { target: at(60), prop: MixerProp::Volume, level: 0.5, ms: 0 }, 2000);
        s.apply(&start(60, "goals/a", 0), 2000);
        assert_eq!(gain(&s, 2, 2010), "gain 0.40");
        // Another channel is not ducked.
        s.apply(&Audio::Start { lane: Addr { channel: 2, layer: Some(10) }, clip: "sfx/x".into(), from: 0, fade_in: 0 }, 2000);
        assert_eq!(gain(&s, 3, 2010), "gain 1.00");
    }

    #[test]
    fn a_voice_that_starts_during_a_duck_ramp_joins_it_where_it_is() {
        let mut s = sound();
        s.apply(&Audio::Level { target: channel(), prop: MixerProp::Duck, level: 0.0, ms: 1000 }, 0);
        s.apply(&start(60, "goals/a", 0), 500);
        assert_eq!(gain(&s, 1, 510), "gain 0.49");
        assert_eq!(gain(&s, 1, 750), "gain 0.25");
        assert_eq!(gain(&s, 1, 1000), "gain 0.00");
    }

    /// Requirements: RP-02.
    #[test]
    fn a_covered_lane_fades_then_pauses_and_comes_back() {
        let mut s = sound();
        s.apply(&start(20, "pause/p", 0), 0);
        s.apply(&Audio::Pause { lane: at(20), fade: 800 }, 1000);
        s.step(1400);
        assert_eq!(gain(&s, 1, 1400), "gain 0.50", "half way down, still playing");
        s.step(1800);
        assert!(!said(&s, 1, "pause"), "silent, but its ramp may still be on its way out");
        s.step(1800 + GRACE);
        assert!(said(&s, 1, "pause"), "paused once silent");
        last(&s, 1);
        s.step(1900);
        assert!(!said(&s, 1, "pause"), "paused only once");
        s.apply(&Audio::Resume { lane: at(20), fade_in: 800 }, 3000);
        assert!(said(&s, 1, "play"));
        assert_eq!(gain(&s, 1, 3400), "gain 0.50");
    }

    /// Requirements: RP-03.
    #[test]
    fn a_resume_during_the_fade_out_turns_it_round() {
        let mut s = sound();
        s.apply(&start(20, "pause/p", 0), 0);
        s.apply(&Audio::Pause { lane: at(20), fade: 1000 }, 100);
        s.step(600);
        s.apply(&Audio::Resume { lane: at(20), fade_in: 1000 }, 600);
        assert!(!said(&s, 1, "pause") && !said(&s, 1, "play"));
        assert_eq!(gain(&s, 1, 1100), "gain 0.75", "from 0.5 back up, no jump");
    }

    /// Requirements: RP-11.
    #[test]
    fn a_stopped_song_fades_out_while_the_next_starts() {
        let mut s = sound();
        s.apply(&start(60, "goals/a", 0), 0);
        s.apply(&Audio::Stop { lane: at(60), fade: 1000 }, 100);
        s.apply(&start(60, "goals/b", 0), 100);
        s.step(600);
        assert_eq!((gain(&s, 1, 600), gain(&s, 2, 600)), ("gain 0.50".into(), "gain 1.00".into()));
        s.step(1100 + GRACE);
        assert!(said(&s, 1, "stop") && !said(&s, 2, "stop"));
        // A stop without a fade stops at once.
        s.apply(&Audio::Stop { lane: at(60), fade: 0 }, 2000);
        assert!(said(&s, 2, "stop"));
    }

    /// Requirements: RP-17.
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

    /// Requirements: RP-42.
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

    /// Requirements: RP-39.
    #[test]
    fn the_playing_lanes_positions_and_real_lengths_go_back() {
        let mut s = sound();
        s.apply(&start(60, "goals/a", 0), 0);
        s.device.heard.lock().unwrap().insert(1, Heard { position: Some(240), length: Some(93_000), ended: false });
        assert_eq!(s.step(250), [Report::Position { lane: at(60), take: 1, ms: 240, length: Some(93_000) }]);
        assert!(s.step(300).is_empty(), "every REPORT ms");
        // A paused song says nothing; the next song in the lane is take 2.
        s.apply(&Audio::Pause { lane: at(60), fade: 0 }, 400);
        assert!(s.step(600).is_empty());
        s.apply(&start(60, "goals/b", 0), 700);
        s.device.heard.lock().unwrap().insert(2, Heard { position: Some(0), length: None, ended: false });
        assert_eq!(s.step(900), [Report::Position { lane: at(60), take: 2, ms: 0, length: None }]);
    }

    #[test]
    fn a_song_whose_sound_ran_out_is_reported_once() {
        let mut s = sound();
        s.apply(&start(60, "goals/a", 0), 0);
        s.device.heard.lock().unwrap().insert(1, Heard { position: Some(93_000), length: Some(93_000), ended: true });
        assert_eq!(s.step(93_010), [Report::Ended { lane: at(60), take: 1 }]);
        assert!(s.step(93_500).is_empty(), "once");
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

    /// Requirements: RP-53.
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
        assert_eq!(gain(&s, 2, 1750), "gain 0.50", "then it fades in");
        // When lane 60 ends, lane 20 comes back (its voice loads its track again where it was).
        s.apply(&Audio::Stop { lane: at(60), fade: 0 }, 3000);
        s.apply(&Audio::Resume { lane: at(20), fade_in: 800 }, 3000);
        assert!(said(&s, 1, "play"));
    }

    /// Requirements: RP-53.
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

    /// Requirements: RP-54.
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

    /// Requirements: RP-55.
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

    // The gain, sample by sample.

    fn levels(curve: Curve, fade: Move) -> Levels {
        Levels { curve, fade, volume: Move::at(1.0), duck: Move::at(1.0), master: Move::at(1.0) }
    }
    fn frames(g: &mut Gain, n: usize) -> Vec<f32> {
        (0..n).map(|_| g.frame()).collect()
    }

    #[test]
    fn a_ramp_moves_every_frame_by_the_same_step() {
        let mut g = Gain::default();
        assert_eq!(g.frame(), 0.0, "silent before its levels");
        g.set(&levels(Curve::Linear, Move { from: 0.0, to: 1.0, ms: 1000 }), 48_000);
        let v = frames(&mut g, 48_100);
        assert_eq!(v[0], 0.0);
        assert!((v[24_000] - 0.5).abs() < 1e-4);
        assert_eq!(v[48_000], 1.0);
        let steps: Vec<f32> = v.windows(2).map(|w| w[1] - w[0]).take(48_000).collect();
        let (lo, hi) = steps.iter().fold((f32::MAX, f32::MIN), |(lo, hi), d| (lo.min(*d), hi.max(*d)));
        assert!(lo > 0.0 && hi - lo < 1e-6, "no steps: every frame moves by 1/48000 ({lo} to {hi})");
    }

    #[test]
    fn the_curve_maps_the_level_of_every_frame() {
        let mut g = Gain::default();
        g.set(&levels(Curve::Square, Move { from: 0.0, to: 1.0, ms: 1000 }), 1000);
        let v = frames(&mut g, 1001);
        assert!((v[500] - 0.25).abs() < 1e-6 && (v[100] - 0.01).abs() < 1e-6);
        // LOG: even in dB, so each frame's step down is the same number of dB.
        g.set(&levels(Curve::Log, Move { from: 1.0, to: 0.5, ms: 500 }), 1000);
        let v = frames(&mut g, 500);
        let db: Vec<f64> = v.windows(2).map(|w| 20.0 * (w[1] as f64 / w[0] as f64).log10()).collect();
        assert!(db.iter().all(|d| (d - db[0]).abs() < 1e-3), "{} … {}", db[0], db[db.len() - 1]);
        assert!((db.iter().sum::<f64>() + 30.0).abs() < 0.1, "0.5 is -30 dB");
    }

    #[test]
    fn the_levels_gains_multiply_and_each_moves_on_its_own() {
        let mut g = Gain::default();
        let l = Levels {
            curve: Curve::Linear,
            fade: Move::at(1.0),
            volume: Move::at(0.5),
            duck: Move { from: 1.0, to: 0.5, ms: 100 },
            master: Move::at(0.8),
        };
        g.set(&l, 1000);
        let v = frames(&mut g, 200);
        assert!((v[0] - 0.4).abs() < 1e-6 && (v[50] - 0.3).abs() < 1e-6 && (v[150] - 0.2).abs() < 1e-6, "{} {} {}", v[0], v[50], v[150]);
    }

    #[test]
    fn new_targets_turn_a_ramp_round_from_where_it_is() {
        let mut g = Gain::default();
        g.set(&levels(Curve::Linear, Move { from: 0.0, to: 1.0, ms: 1000 }), 1000);
        frames(&mut g, 600);
        // The `from` is only for a voice's first levels: a later move starts where the gain is.
        g.set(&levels(Curve::Linear, Move { from: 0.9, to: 0.0, ms: 600 }), 1000);
        let v = frames(&mut g, 601);
        assert!((v[0] - 0.6).abs() < 1e-6 && (v[300] - 0.3).abs() < 1e-6 && v[600] == 0.0, "{} {}", v[0], v[300]);
    }

    #[test]
    fn a_change_at_once_moves_over_the_declick() {
        let mut g = Gain::default();
        g.set(&levels(Curve::Linear, Move::at(1.0)), 1000);
        g.set(&levels(Curve::Linear, Move { from: 1.0, to: 0.0, ms: 0 }), 1000);
        let v = frames(&mut g, 7);
        assert_eq!(v[..6].iter().map(|x| (x * 10.0).round() / 10.0).collect::<Vec<_>>(), [1.0, 0.8, 0.6, 0.4, 0.2, 0.0]);
    }

    /// The source on the output's thread: the gain on every sample of every channel, and the time played.
    #[cfg(feature = "sound")]
    #[test]
    fn the_mixed_source_applies_the_gain_and_counts_what_it_played() {
        use std::num::NonZero;

        use rodio::buffer::SamplesBuffer;

        let ctl = Arc::new(Ctl::default());
        // One second of stereo at 1000 Hz, all ones.
        let buf = SamplesBuffer::new(NonZero::new(2).unwrap(), NonZero::new(1000).unwrap(), vec![1.0; 2000]);
        let mut m = Mixed::new(buf, ctl.clone());
        ctl.set(&levels(Curve::Linear, Move { from: 0.0, to: 1.0, ms: 1000 }));
        let v: Vec<f32> = m.by_ref().take(1000).collect();
        assert_eq!(v[0], v[1], "both channels of a frame have its gain");
        assert!((v[500] - 0.25).abs() < 1e-6, "frame 250 is a quarter up: {}", v[500]);
        assert_eq!(ctl.played(), 500);
        assert!(!ctl.ended());
        assert_eq!(m.by_ref().count(), 1000);
        assert!(ctl.ended() && ctl.played() == 1000, "it ran out after one second");
        // A gated source counts from its first sound.
        let ctl = Arc::new(Ctl::default());
        ctl.gate();
        let mut sound = vec![0.0; 400];
        sound.extend([0.5; 1600]);
        let mut m = Mixed::new(SamplesBuffer::new(NonZero::new(2).unwrap(), NonZero::new(1000).unwrap(), sound), ctl.clone());
        assert_eq!(m.by_ref().count(), 2000);
        assert_eq!(ctl.played(), 800, "the 200 ms of silence before it are not counted");
    }
}
