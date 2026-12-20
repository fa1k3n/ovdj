//! The real sound output (feature `sound`): each channel's mix on each of its outputs (#58).
//!
//! A voice is decoded once. Its samples, with the voice's gain ([`Mixed`]), go through a [`Tee`] to one [`Leg`]
//! per output of its channel: each leg is a source on that output's stream, so every output plays the same voices,
//! and an output that is lost takes only its own legs with it. A leg of a muted output plays silence (it pulls the
//! samples as the others do), so the device stays open and in step, and unmuting it makes the song heard there from
//! where it is. Each output has its own clock: the output that asks first moves the voice on and the others take
//! the same samples from their queue, a little later; a queue holds half a second at most.
//!
//! The devices come from a [`Backend`]: the sound server's (cpal's PulseAudio host, which lists the sinks of
//! PipeWire or PulseAudio by name, Bluetooth speakers included; ALSA's when there is no sound server) in the server,
//! a fake in the tests. Channels on the same device share its one stream and are mixed there, each with its own
//! master volume and duck (in its voices' gain). An output whose device is not there is `missing`, one that goes
//! away `lost` (its stream says so, or the device is no longer in the list, looked at every [`LIST`] ms); both are
//! tried again every [`RETRY`] ms. When an output is back, the voices of its channel that still play (on another
//! output) get a leg on it, from where they are.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;

use rodio::{ChannelCount, Decoder, Sample, SampleRate, Source};

use crate::sound::{DECLICK_MS, Device, Found, Gain, Health, Heard, Levels, Output, Voice, file_problem};

/// How long between tries when a device is not there, ms.
pub const RETRY: u64 = 2_000;
/// How often the devices are listed, to see one go that its stream does not tell of, ms.
pub const LIST: u64 = 500;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// Between a voice and its source on an output's thread.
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
        *lock(&self.levels) = Some(*l);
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
    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
}

/// Both sides (all channels) of a song to one: the mean of each frame (`mono = true`, for a PA with one input).
pub struct Mono<S> {
    inner: S,
}

impl<S: Source> Mono<S> {
    pub fn new(inner: S) -> Mono<S> {
        Mono { inner }
    }
}

impl<S: Source> Iterator for Mono<S> {
    type Item = Sample;
    fn next(&mut self) -> Option<Sample> {
        let n = self.inner.channels().get();
        let mut sum = 0.0;
        for _ in 0..n {
            sum += self.inner.next()?;
        }
        Some(sum / n as Sample)
    }
}

impl<S: Source> Source for Mono<S> {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(1).expect("one")
    }
    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
}

/// Frames taken from the voice at a time.
const CHUNK: usize = 64;

/// One voice's samples to each of its legs: whichever leg asks first takes them from the voice, and every leg
/// gets the same in its own queue.
pub struct Tee {
    inner: Mutex<TeeIn>,
    channels: ChannelCount,
    rate: SampleRate,
}

struct TeeIn {
    src: Box<dyn Source + Send>,
    /// A queue per leg; `None` once the leg is gone.
    queues: Vec<Option<VecDeque<Sample>>>,
    ended: bool,
}

impl Tee {
    pub fn new(src: Box<dyn Source + Send>) -> Arc<Tee> {
        let (channels, rate) = (src.channels(), src.sample_rate());
        Arc::new(Tee { inner: Mutex::new(TeeIn { src, queues: Vec::new(), ended: false }), channels, rate })
    }

    /// A queue for a new leg: it gets the samples from now.
    fn join(&self) -> usize {
        let mut t = lock(&self.inner);
        t.queues.push(Some(VecDeque::new()));
        t.queues.len() - 1
    }

    fn leave(&self, i: usize) {
        if let Some(q) = lock(&self.inner).queues.get_mut(i) {
            *q = None;
        }
    }

    /// Up to `n` samples (whole frames) for leg `i`; none when the voice is over and the queue empty.
    fn take(&self, i: usize, n: usize, out: &mut VecDeque<Sample>) {
        let ch = self.channels.get() as usize;
        // At most half a second waits for a leg that is behind (or stalled): the oldest frames go.
        let cap = (self.rate.get() as usize / 2).max(CHUNK) * ch;
        let mut t = lock(&self.inner);
        let TeeIn { src, queues, ended } = &mut *t;
        while !*ended && queues.get(i).and_then(|q| q.as_ref()).is_some_and(|q| q.len() < n) {
            let mut frames = Vec::with_capacity(CHUNK * ch);
            'pull: for _ in 0..CHUNK {
                for _ in 0..ch {
                    match src.next() {
                        Some(x) => frames.push(x),
                        None => {
                            *ended = true;
                            break 'pull;
                        }
                    }
                }
            }
            frames.truncate(frames.len() - frames.len() % ch);
            for q in queues.iter_mut().flatten() {
                q.extend(&frames);
                if q.len() > cap {
                    let over = q.len() - cap;
                    q.drain(..over.div_ceil(ch) * ch);
                }
            }
        }
        if let Some(Some(q)) = queues.get_mut(i) {
            let n = n.min(q.len());
            out.extend(q.drain(..n));
        }
    }
}

/// A voice on one output: its samples from the [`Tee`], silent while the output is muted. Muting and unmuting
/// move over [`DECLICK_MS`].
pub struct Leg {
    tee: Arc<Tee>,
    i: usize,
    mute: Arc<AtomicBool>,
    local: VecDeque<Sample>,
    g: f32,
    step: f32,
    left: u16,
}

impl Leg {
    /// A leg on the tee; `fade_in`: it joins a voice that plays, so it comes up from silence.
    pub fn new(tee: Arc<Tee>, mute: Arc<AtomicBool>, fade_in: bool) -> Leg {
        let i = tee.join();
        let g = if fade_in || mute.load(Ordering::Relaxed) { 0.0 } else { 1.0 };
        let step = 1.0 / (tee.rate.get() as f32 * DECLICK_MS as f32 / 1000.0).max(1.0);
        Leg { tee, i, mute, local: VecDeque::new(), g, step, left: 0 }
    }
}

impl Drop for Leg {
    fn drop(&mut self) {
        self.tee.leave(self.i);
    }
}

impl Iterator for Leg {
    type Item = Sample;
    fn next(&mut self) -> Option<Sample> {
        if self.local.is_empty() {
            self.tee.take(self.i, CHUNK * self.tee.channels.get() as usize, &mut self.local);
        }
        let x = self.local.pop_front()?;
        if self.left == 0 {
            self.left = self.tee.channels.get();
            let to = if self.mute.load(Ordering::Relaxed) { 0.0 } else { 1.0 };
            self.g = if self.g < to { (self.g + self.step).min(to) } else { (self.g - self.step).max(to) };
        }
        self.left -= 1;
        Some(x * self.g)
    }
}

impl Source for Leg {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        self.tee.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.tee.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// The test tone (`MIXER ch TEST`): 440 Hz at −12 dBFS for 1.5 s, in and out over 20 ms.
pub struct Tone {
    n: u32,
}

impl Tone {
    pub const RATE: u32 = 48_000;
    pub const MS: u32 = 1_500;
    pub fn new() -> Tone {
        Tone { n: 0 }
    }
}

impl Default for Tone {
    fn default() -> Self {
        Tone::new()
    }
}

impl Iterator for Tone {
    type Item = Sample;
    fn next(&mut self) -> Option<Sample> {
        let total = Tone::RATE * Tone::MS / 1000;
        if self.n >= total {
            return None;
        }
        let ramp = (Tone::RATE / 50) as f32;
        let edge = (self.n.min(total - self.n) as f32 / ramp).min(1.0);
        let t = self.n as f32 / Tone::RATE as f32;
        self.n += 1;
        Some(0.25 * edge * (2.0 * std::f32::consts::PI * 440.0 * t).sin())
    }
}

impl Source for Tone {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(1).expect("one")
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(Tone::RATE).expect("a rate")
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_millis(Tone::MS as u64))
    }
}

/// Where the output devices come from.
pub trait Backend {
    /// The output devices there are now.
    fn list(&mut self) -> Result<Vec<Found>, String>;
    /// A stream on a device (`None`: the system's default), and the device's description. The error is words for
    /// the operator.
    fn open(&mut self, id: Option<&str>) -> Result<(Box<dyn Stream>, String), String>;
}

/// An open output stream: sources added to it are mixed.
pub trait Stream {
    /// Play a source here, paused until told.
    fn add(&self, src: Box<dyn Source + Send>) -> Box<dyn Play>;
    /// Why the device went away, once it did.
    fn gone(&self) -> Option<String>;
}

/// A source on a stream.
pub trait Play {
    fn play(&self);
    fn pause(&self);
    fn stop(&self);
}

/// One voice on the outputs of its channel: a leg per output, all paused, played and stopped together. A voice
/// waits, paused, for its first levels, so the song starts at the gain it should.
struct Legs {
    tee: Arc<Tee>,
    ctl: Arc<Ctl>,
    legs: Mutex<Vec<(usize, Box<dyn Play>)>>,
    /// (it had its first levels, it should play)
    run: Mutex<(bool, bool)>,
}

impl Legs {
    fn new(src: Box<dyn Source + Send>, ctl: Arc<Ctl>) -> Arc<Legs> {
        let tee = Tee::new(Box::new(Mixed::new(src, ctl.clone())));
        Arc::new(Legs { tee, ctl, legs: Mutex::default(), run: Mutex::new((false, true)) })
    }
    /// A leg on device `dev`'s stream.
    fn add(&self, dev: usize, stream: &dyn Stream, mute: Arc<AtomicBool>, fade_in: bool) {
        let p = stream.add(Box::new(Leg::new(self.tee.clone(), mute, fade_in)));
        if *lock(&self.run) == (true, true) {
            p.play();
        }
        lock(&self.legs).push((dev, p));
    }
    fn drop_dev(&self, dev: usize) {
        lock(&self.legs).retain(|(d, _)| *d != dev);
    }
    fn each(&self, f: impl Fn(&dyn Play)) {
        lock(&self.legs).iter().for_each(|(_, p)| f(p.as_ref()));
    }
    fn levels(&self, l: &Levels) {
        self.ctl.set(l);
        let mut run = lock(&self.run);
        if !std::mem::replace(&mut run.0, true) && run.1 {
            self.each(|p| p.play());
        }
    }
    fn pause(&self) {
        lock(&self.run).1 = false;
        self.each(|p| p.pause());
    }
    fn play(&self) {
        let mut run = lock(&self.run);
        run.1 = true;
        if run.0 {
            self.each(|p| p.play());
        }
    }
    fn stop(&self) {
        self.each(|p| p.stop());
    }
}

/// A file.
struct FileVoice {
    legs: Arc<Legs>,
    from: u64,
    length: Option<u64>,
}

impl Voice for FileVoice {
    fn levels(&mut self, l: &Levels) {
        self.legs.levels(l);
    }
    fn pause(&mut self) {
        self.legs.pause();
    }
    fn play(&mut self) {
        self.legs.play();
    }
    fn stop(&mut self) {
        self.legs.stop();
    }
    fn heard(&self) -> Heard {
        Heard { position: Some(self.from + self.legs.ctl.played()), length: self.length, ended: self.legs.ctl.ended() }
    }
}

impl Drop for FileVoice {
    fn drop(&mut self) {
        self.legs.stop();
    }
}

/// A Spotify track: the tapped sound of Spotify's player, while this voice has the player. It keeps where it
/// is (from the samples played, counted from the first sound after each start or resume, so the player's
/// delay is not counted), so that it can load its track again there when another voice took the player. Its
/// sound goes to every output of its channel, as a file's does.
#[cfg(feature = "spotify")]
struct SpotifyVoice {
    legs: Arc<Legs>,
    sp: Arc<spotify::Spotify>,
    uri: String,
    take: u64,
    from: u64,
}

#[cfg(feature = "spotify")]
impl SpotifyVoice {
    fn position(&self) -> u64 {
        self.from + self.legs.ctl.played()
    }
}

#[cfg(feature = "spotify")]
impl Voice for SpotifyVoice {
    fn levels(&mut self, l: &Levels) {
        self.legs.levels(l);
    }
    fn pause(&mut self) {
        self.legs.pause();
        self.sp.pause_take(self.take);
    }
    fn play(&mut self) {
        match self.sp.resume_take(self.take, &self.uri, self.position()) {
            Ok(n) => self.take = n,
            Err(e) => eprintln!("sound: {} {e}", self.uri),
        }
        self.legs.ctl.gate();
        self.legs.play();
    }
    fn stop(&mut self) {
        self.legs.stop();
        self.sp.stop_take(self.take);
    }
    fn heard(&self) -> Heard {
        Heard { position: Some(self.position()), length: None, ended: false }
    }
}

#[cfg(feature = "spotify")]
impl Drop for SpotifyVoice {
    fn drop(&mut self) {
        self.legs.stop();
        self.sp.stop_take(self.take);
    }
}

/// A channel's outputs, as `default.toml` has them: the device ids (`default`, or as [`crate::sound::resolve`]
/// gives them) and whether each starts muted.
#[derive(Clone, Debug, PartialEq)]
pub struct Route {
    pub channel: u32,
    pub outputs: Vec<(String, bool)>,
    pub mono: bool,
}

/// A device, opened once for every output on it.
struct Dev {
    id: String,
    stream: Option<Box<dyn Stream>>,
    output: Output,
    error: Option<String>,
    name: Option<String>,
    tried: Option<u64>,
}

/// An output of a channel.
struct Out {
    dev: usize,
    mute: Arc<AtomicBool>,
    told: Option<Health>,
}

/// The outputs of every channel.
pub struct Speakers<B: Backend> {
    backend: B,
    devs: Vec<Dev>,
    outs: BTreeMap<(u32, usize), Out>,
    mono: Vec<u32>,
    /// Each channel's voices, to give them a leg on an output that is back.
    voices: HashMap<u32, Vec<Weak<Legs>>>,
    /// Test tones that sound, and until when.
    tones: Vec<(u64, Box<dyn Play>)>,
    listed: Option<u64>,
    now: u64,
    /// Spotify's player, whose sound is one more source (feature `spotify`).
    #[cfg(feature = "spotify")]
    spotify: Option<Arc<spotify::Spotify>>,
}

impl<B: Backend> Speakers<B> {
    pub fn new(backend: B, routes: &[Route]) -> Speakers<B> {
        let mut devs: Vec<Dev> = Vec::new();
        let mut outs = BTreeMap::new();
        for r in routes {
            for (n, (id, muted)) in r.outputs.iter().enumerate() {
                let dev = devs.iter().position(|d| d.id == *id).unwrap_or_else(|| {
                    devs.push(Dev { id: id.clone(), stream: None, output: Output::Missing, error: None, name: None, tried: None });
                    devs.len() - 1
                });
                outs.insert((r.channel, n + 1), Out { dev, mute: Arc::new(AtomicBool::new(*muted)), told: None });
            }
        }
        Speakers {
            backend,
            devs,
            outs,
            mono: routes.iter().filter(|r| r.mono).map(|r| r.channel).collect(),
            voices: HashMap::new(),
            tones: Vec::new(),
            listed: None,
            now: 0,
            #[cfg(feature = "spotify")]
            spotify: None,
        }
    }

    /// With Spotify tracks played through `sp`.
    #[cfg(feature = "spotify")]
    pub fn with_spotify(mut self, sp: Arc<spotify::Spotify>) -> Speakers<B> {
        self.spotify = Some(sp);
        self
    }

    /// A voice on every output of the channel that is open now; `None` when none is.
    fn voice(&mut self, channel: u32, src: Box<dyn Source + Send>, ctl: Arc<Ctl>) -> Option<Arc<Legs>> {
        let src: Box<dyn Source + Send> = if self.mono.contains(&channel) { Box::new(Mono::new(src)) } else { src };
        let legs = Legs::new(src, ctl);
        for ((_, _), o) in self.outs.range((channel, 0)..=(channel, usize::MAX)) {
            if let Some(s) = &self.devs[o.dev].stream {
                legs.add(o.dev, s.as_ref(), o.mute.clone(), false);
            }
        }
        if lock(&legs.legs).is_empty() {
            return None;
        }
        let list = self.voices.entry(channel).or_default();
        list.retain(|w| w.strong_count() > 0);
        list.push(Arc::downgrade(&legs));
        Some(legs)
    }

    /// Device `d` is open: the voices of its channels that play on get a leg on it, from where they are.
    fn dev_up(&mut self, d: usize) {
        let Some(stream) = &self.devs[d].stream else { return };
        for ((c, _), o) in self.outs.iter().filter(|(_, o)| o.dev == d) {
            for legs in self.voices.get(c).into_iter().flatten().filter_map(Weak::upgrade) {
                legs.add(d, stream.as_ref(), o.mute.clone(), true);
            }
        }
    }

    fn dev_down(&mut self, d: usize, why: String) {
        let dev = &mut self.devs[d];
        dev.stream = None;
        dev.output = Output::Lost;
        dev.error = Some(why);
        dev.tried = Some(self.now);
        for legs in self.voices.values().flatten().filter_map(Weak::upgrade) {
            legs.drop_dev(d);
        }
    }
}

impl<B: Backend> Device for Speakers<B> {
    fn open(&mut self, channel: u32, path: &Path, from: u64) -> Result<Option<Box<dyn Voice>>, String> {
        // The file is checked even without a device, so a missing file shows before the match.
        let file = std::fs::File::open(path).map_err(|e| file_problem(&e))?;
        let mut dec = Decoder::try_from(file).map_err(|e| format!("could not be played: the file cannot be decoded ({e})"))?;
        let length = dec.total_duration().map(|d| d.as_millis() as u64);
        if from > 0 {
            if let Err(e) = dec.try_seek(Duration::from_millis(from)) {
                eprintln!("sound: {}: cannot seek to {from} ms: {e}", path.display());
            }
        }
        let Some(legs) = self.voice(channel, Box::new(dec), Arc::default()) else { return Ok(None) };
        Ok(Some(Box::new(FileVoice { legs, from, length })))
    }

    #[cfg(feature = "spotify")]
    fn open_spotify(&mut self, channel: u32, uri: &str, from: u64) -> Result<Option<Box<dyn Voice>>, String> {
        let Some(sp) = self.spotify.clone() else { return Err("could not be played: this server plays no Spotify".into()) };
        let up = self.outs.iter().any(|((c, _), o)| *c == channel && self.devs[o.dev].stream.is_some());
        if !up {
            return Ok(None);
        }
        let take = sp.take(uri, from)?;
        let ctl = Arc::new(Ctl::default());
        ctl.gate();
        let legs = self.voice(channel, Box::new(spotify::PcmSource::new(sp.pcm())), ctl).expect("an output is open");
        Ok(Some(Box::new(SpotifyVoice { legs, sp, uri: uri.to_string(), take, from })))
    }

    #[cfg(feature = "spotify")]
    fn cue_spotify(&mut self, uri: &str, from: u64) {
        if let Some(sp) = &self.spotify {
            sp.cue(uri, from);
        }
    }

    fn mute(&mut self, channel: u32, output: usize, muted: bool) {
        if let Some(o) = self.outs.get(&(channel, output)) {
            o.mute.store(muted, Ordering::Relaxed);
        }
    }

    fn test(&mut self, channel: u32, output: Option<usize>) {
        for ((_, n), o) in self.outs.range((channel, 0)..=(channel, usize::MAX)) {
            let wanted = output.map_or(!o.mute.load(Ordering::Relaxed), |w| w == *n);
            if let Some(s) = self.devs[o.dev].stream.as_ref().filter(|_| wanted) {
                let p = s.add(Box::new(Tone::new()));
                p.play();
                self.tones.push((self.now + Tone::MS as u64 + 500, p));
            }
        }
    }

    fn check(&mut self, now: u64) -> Vec<(u32, usize, Health)> {
        self.now = now;
        self.tones.retain(|(until, _)| *until > now);
        // A stream that says its device went away.
        for d in 0..self.devs.len() {
            if let Some(why) = self.devs[d].stream.as_ref().and_then(|s| s.gone()) {
                eprintln!("sound: the output {} is gone ({why}); trying again every 2 s", self.devs[d].id);
                self.dev_down(d, format!("The sound output stopped: {why}"));
            }
        }
        // A device no longer in the list: the sound server may have moved its stream elsewhere without a word.
        let named = self.devs.iter().any(|d| d.stream.is_some() && d.id != "default");
        if named && self.listed.is_none_or(|t| now.saturating_sub(t) >= LIST) {
            self.listed = Some(now);
            if let Ok(found) = self.backend.list() {
                for d in 0..self.devs.len() {
                    let dev = &self.devs[d];
                    if dev.stream.is_some() && dev.id != "default" && !found.iter().any(|f| f.id == dev.id) {
                        eprintln!("sound: the output {} is gone; trying again every 2 s", dev.id);
                        self.dev_down(d, "The sound output stopped: the device is gone (unplugged or switched off?)".into());
                    }
                }
            }
        }
        // Devices not open: tried again every 2 s.
        for d in 0..self.devs.len() {
            let dev = &mut self.devs[d];
            if dev.stream.is_some() || dev.tried.is_some_and(|t| now.saturating_sub(t) < RETRY) {
                continue;
            }
            dev.tried = Some(now);
            let id = (dev.id != "default").then_some(dev.id.as_str());
            match self.backend.open(id) {
                Ok((s, name)) => {
                    eprintln!("sound: playing on {name} ({})", dev.id);
                    dev.stream = Some(s);
                    dev.output = Output::Ok;
                    dev.error = None;
                    dev.name = Some(name);
                    self.dev_up(d);
                }
                // A lost device stays "lost" until it is back.
                Err(_) if dev.output == Output::Lost => {}
                Err(e) => {
                    dev.output = Output::Missing;
                    dev.error = Some(format!("No sound output: {e}"));
                }
            }
        }
        let mut changed = Vec::new();
        for ((c, n), o) in self.outs.iter_mut() {
            let d = &self.devs[o.dev];
            let h = Health { output: d.output, error: d.error.clone(), name: d.name.clone() };
            if o.told.as_ref() != Some(&h) {
                o.told = Some(h.clone());
                changed.push((*c, *n, h));
            }
        }
        changed
    }
}

/// The devices of the sound server through cpal: its PulseAudio host when there is a sound server (PipeWire or
/// PulseAudio, Bluetooth speakers included), else ALSA's.
pub struct Cpal {
    host: Option<rodio::cpal::Host>,
}

impl Cpal {
    pub fn new() -> Cpal {
        Cpal { host: None }
    }

    fn host(&mut self) -> &rodio::cpal::Host {
        self.host.get_or_insert_with(rodio::cpal::default_host)
    }

    /// The host's name (`PulseAudio`, `ALSA`).
    pub fn host_name(&mut self) -> String {
        self.host().id().name().to_string()
    }

    fn find(&mut self, id: Option<&str>) -> Result<rodio::Device, String> {
        use rodio::DeviceTrait;
        use rodio::cpal::traits::HostTrait;
        let host = self.host();
        let dev = match id {
            None => host.default_output_device(),
            Some(id) => host.output_devices().map_err(|e| e.to_string())?.find(|d| d.id().is_ok_and(|x| x.id() == id)),
        };
        dev.ok_or_else(|| match id {
            None => "no default output device".to_string(),
            Some(id) => format!("{id} is not there"),
        })
    }
}

impl Default for Cpal {
    fn default() -> Self {
        Cpal::new()
    }
}

fn describe(d: &rodio::Device) -> String {
    use rodio::DeviceTrait;
    d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| "an output".into())
}

impl Backend for Cpal {
    fn list(&mut self) -> Result<Vec<Found>, String> {
        use rodio::DeviceTrait;
        use rodio::cpal::traits::HostTrait;
        let r = self.host().output_devices().map_err(|e| e.to_string()).map(|ds| {
            ds.filter_map(|d| d.id().ok().map(|id| Found { id: id.id().to_string(), description: describe(&d) })).collect()
        });
        if r.is_err() {
            // The sound server may have restarted: connect again next time.
            self.host = None;
        }
        r
    }

    fn open(&mut self, id: Option<&str>) -> Result<(Box<dyn Stream>, String), String> {
        use rodio::{CpalErrorKind, DeviceSinkBuilder};
        let d = self.find(id)?;
        let name = match id {
            None => format!("System default ({})", describe(&d)),
            Some(_) => describe(&d),
        };
        let gone: Arc<Mutex<Option<String>>> = Arc::default();
        let g = gone.clone();
        let mut s = DeviceSinkBuilder::from_device(d)
            .map_err(|e| e.to_string())?
            .with_error_callback(move |e: rodio::CpalError| match e.kind() {
                CpalErrorKind::DeviceNotAvailable | CpalErrorKind::HostUnavailable | CpalErrorKind::StreamInvalidated => {
                    *lock(&g) = Some(e.to_string());
                }
                CpalErrorKind::Xrun => {}
                _ => eprintln!("sound: {e}"),
            })
            .open_stream()
            .map_err(|e| {
                self.host = None;
                e.to_string()
            })?;
        s.log_on_drop(false);
        Ok((Box::new(RodioStream { sink: s, gone }), name))
    }
}

struct RodioStream {
    sink: rodio::MixerDeviceSink,
    gone: Arc<Mutex<Option<String>>>,
}

impl Stream for RodioStream {
    fn add(&self, src: Box<dyn Source + Send>) -> Box<dyn Play> {
        let p = rodio::Player::connect_new(self.sink.mixer());
        p.pause();
        p.append(src);
        Box::new(p)
    }
    fn gone(&self) -> Option<String> {
        lock(&self.gone).take()
    }
}

impl Play for rodio::Player {
    fn play(&self) {
        rodio::Player::play(self);
    }
    fn pause(&self) {
        rodio::Player::pause(self);
    }
    fn stop(&self) {
        rodio::Player::stop(self);
    }
}

/// `rinkdj-rcp --list-outputs`: the outputs to put in `default.toml`.
pub fn list_outputs() -> Result<String, String> {
    let mut c = Cpal::new();
    let host = c.host_name();
    let found = c.list()?;
    let mut s = format!("Sound outputs ({host}); put the id in default.toml as an output's name:\n\n  default  (the system's default output)\n");
    for f in &found {
        s += &format!("  {}  ({})\n", f.id, f.description);
    }
    if found.is_empty() {
        s += "  (no output devices found)\n";
    }
    Ok(s)
}
