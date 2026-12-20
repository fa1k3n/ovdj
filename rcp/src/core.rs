//! The core (handover step 2): lanes, queues and mixer levels. It takes a command, the time and its state, and
//! gives a reply, events and audio instructions. No network, disk or sound: media lengths come from an index that
//! an edge (the media scanner, or a test) fills in, and the time is a number of milliseconds handed in.
//!
//! The rules are the spec's, with the decisions of 2026-12-20:
//! - A lane is a layer; on a channel a higher layer covers a lower one. Starting a lane covers the playing lanes
//!   below it (suspended when the lane is set to resume, else ended `REPLACED`) and ends every lane above it.
//!   When nothing on the channel plays any more, the highest suspended lane resumes.
//! - A plain PLAY on a playing lane does nothing, whatever is cued.
//! - When a song ends for any reason but CLEAR, it goes to Played and the next song from the queue is cued,
//!   unless one is cued already. `END` is sent when the song starts to fade out.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use serde_json::{Map, Value, json};

use crate::line::{Addr, Command, LaneOp, MixerProp, QueueOp, Topic};

/// What the media index knows of a clip.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipInfo {
    pub length: u64,
    pub title: Option<String>,
    pub artist: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Run {
    Running,
    Paused,
    /// Covered by a higher lane; `paused` says how it was when covered.
    Suspended {
        paused: bool,
    },
}

/// The song in a lane's foreground.
#[derive(Clone, Debug, PartialEq)]
pub struct Fg {
    pub clip: String,
    pub length: u64,
    /// Where it was cued from: its start point, kept in Played.
    pub start: u64,
    /// The position at `since`.
    pub pos: u64,
    pub since: u64,
    pub run: Run,
}

impl Fg {
    pub fn position(&self, now: u64) -> u64 {
        match self.run {
            Run::Running => (self.pos + now.saturating_sub(self.since)).min(self.length),
            _ => self.pos,
        }
    }
    /// Fix the position at `now`, before the state changes.
    fn settle(&mut self, now: u64) {
        self.pos = self.position(now);
        self.since = now;
    }
    fn sounding(&self) -> bool {
        matches!(self.run, Run::Running | Run::Paused)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cue {
    pub clip: String,
    pub seek: u64,
    pub mix: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lane {
    pub name: String,
    /// Suspended, rather than ended, when a higher lane covers it.
    pub resume: bool,
    pub volume: f64,
    pub fg: Option<Fg>,
    pub bg: Option<Cue>,
    pub queue: VecDeque<Cue>,
    /// Played, newest first.
    pub history: Vec<Cue>,
    /// Each song's start point on this lane (the last one used), in ms; a song not here starts at 0.
    pub starts: BTreeMap<String, u64>,
}

impl Lane {
    pub fn new(name: &str, resume: bool) -> Lane {
        Lane { name: name.into(), resume, volume: 1.0, fg: None, bg: None, queue: VecDeque::new(), history: Vec::new(), starts: BTreeMap::new() }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Channel {
    pub master: f64,
    pub duck: f64,
    /// How the channel's levels map to gain.
    pub curve: Curve,
    pub lanes: BTreeMap<u32, Lane>,
    /// How the sound output is, as the audio edge last said; none until an edge says.
    pub output: Option<OutputState>,
}

/// How a channel's levels (lane volume, duck, master volume and fades, 0 to 2) map to gain. Each level is
/// mapped on its own and the gains multiply; a fade moves its level evenly and maps every step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curve {
    /// The gain is the level.
    Linear,
    /// The gain is the level squared, as the engine does it: 0.5 is a quarter (-12 dB), 2.0 is 4× (+12 dB).
    #[default]
    Square,
    /// Even in dB: 1.0 is 0 dB and each 0.1 below is 6 dB less, down to -60 dB just above 0.0; 0.0 is silence.
    /// Above 1.0 it is as SQUARE (2.0 is +12 dB), so no level can go further up than with SQUARE.
    Log,
}

impl Curve {
    pub fn parse(w: &str) -> Option<Curve> {
        match w.to_ascii_uppercase().as_str() {
            "LINEAR" => Some(Curve::Linear),
            "SQUARE" => Some(Curve::Square),
            "LOG" => Some(Curve::Log),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Curve::Linear => "LINEAR",
            Curve::Square => "SQUARE",
            Curve::Log => "LOG",
        }
    }
    /// The gain for a level.
    pub fn gain(self, level: f64) -> f64 {
        let l = level.max(0.0);
        match self {
            Curve::Linear => l,
            Curve::Square => l * l,
            Curve::Log if l == 0.0 => 0.0,
            Curve::Log if l <= 1.0 => 10f64.powf(60.0 * (l - 1.0) / 20.0),
            Curve::Log => l * l,
        }
    }
}

/// The channel's sound output: `ok`, `missing` (no device yet), `lost` (gone while running) or `off` (no sound
/// on purpose), and what went wrong last, in words for the operator.
#[derive(Clone, Debug, PartialEq)]
pub struct OutputState {
    pub state: String,
    pub error: Option<String>,
}

/// A change for the screens: `101 NAME` and a line of JSON.
#[derive(Clone, Debug, PartialEq)]
pub struct Event {
    pub name: &'static str,
    pub topic: Topic,
    pub body: Map<String, Value>,
}

/// What the audio engine should do. The core decides; an edge plays.
#[derive(Clone, Debug, PartialEq)]
pub enum Audio {
    Start {
        lane: Addr,
        clip: String,
        from: u64,
        fade_in: u64,
    },
    Stop {
        lane: Addr,
        fade: u64,
    },
    Pause {
        lane: Addr,
        fade: u64,
    },
    Resume {
        lane: Addr,
        fade_in: u64,
    },
    Level {
        target: Addr,
        prop: MixerProp,
        level: f64,
        ms: u64,
    },
    /// Hold a Spotify track ready at `from`, so that its `Start` begins in ms: the one hot Spotify cue. Only one
    /// Spotify track can sound at a time, so the edge loads it when no Spotify track sounds.
    Cue {
        lane: Addr,
        clip: String,
        from: u64,
    },
    /// How the channel's levels map to gain from now.
    Curve {
        channel: u32,
        curve: Curve,
    },
}

/// The answer to a command, before the hub adds the code and the command's name.
#[derive(Clone, Debug, PartialEq)]
pub enum Reply {
    /// 202
    Ok,
    /// 201 and one line
    One(String),
    /// 200, lines and an empty line
    List(Vec<String>),
}

#[derive(Debug, Default, PartialEq)]
pub struct Fx {
    pub events: Vec<Event>,
    pub audio: Vec<Audio>,
}

impl Fx {
    pub(crate) fn ev(&mut self, name: &'static str, body: Value) {
        let Value::Object(body) = body else { unreachable!("events are objects") };
        self.events.push(Event { name, topic: Topic::State, body });
    }
}

/// What the media scanner saw change in the folder since it last looked.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaChange {
    /// Clips new to the index (new files, files back again, and the new names of renamed files), and clips
    /// whose file changed.
    pub added: Vec<(String, ClipInfo)>,
    /// Clips whose file is gone: now missing.
    pub removed: Vec<String>,
    /// Old name → new name: the same content under another path. The old name leaves the index.
    pub renamed: Vec<(String, String)>,
}

impl MediaChange {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty() && self.renamed.is_empty()
    }
}

/// How long a covered or resumed song fades when no MIX is given.
pub const FADE: u64 = 800;

pub struct Core {
    pub channels: BTreeMap<u32, Channel>,
    pub media: BTreeMap<String, ClipInfo>,
    /// Clips whose file went away. Lanes keep them, reported missing, until the file comes back or turns up
    /// under another name.
    pub missing: BTreeSet<String>,
    /// The one Spotify cue held ready (only one Spotify track can sound at a time).
    pub(crate) hot: Option<Addr>,
}

pub fn is_spotify(clip: &str) -> bool {
    clip.starts_with("spotify:")
}

impl Default for Core {
    fn default() -> Self {
        Core::new()
    }
}

impl Core {
    /// Lane names: 1 to 60 characters, not only spaces.
    fn lane_name(name: &str) -> Result<String, u16> {
        let n = name.trim();
        if n.is_empty() || n.chars().count() > 60 { Err(403) } else { Ok(n.to_string()) }
    }

    /// The start point for `clip` on lane `a`: `seek` when given (and it becomes the lane's start point for the
    /// song), else the last one used there. Checked against the song's length. A SEEK sends no `START`: the
    /// command's own event (`seek` in LOADBG and QUEUE, `position` in PLAY) says it.
    fn seek_for(&mut self, a: Addr, clip: &str, seek: Option<u64>, length: u64) -> Result<u64, u16> {
        let lane = self.lane(a)?;
        let ms = seek.unwrap_or_else(|| lane.starts.get(clip).copied().unwrap_or(0));
        if ms >= length.max(1) {
            return Err(403);
        }
        if seek.is_some() {
            self.set_start(a, clip, ms, &mut Fx::default());
        }
        Ok(ms)
    }

    /// A song's start point on a lane; `START` when it changed.
    fn set_start(&mut self, a: Addr, clip: &str, ms: u64, fx: &mut Fx) {
        let lane = self.lane(a).expect("lane");
        let was = lane.starts.get(clip).copied().unwrap_or(0);
        if ms == 0 {
            lane.starts.remove(clip);
        } else {
            lane.starts.insert(clip.to_string(), ms);
        }
        if was != ms {
            fx.ev("START", json!({"layer": a.to_string(), "clip": clip, "seek": ms}));
        }
    }

    /// The default lanes: background music low, interruptions high, crowd sound effects on channel 2.
    pub fn new() -> Core {
        let music = [
            (10, "Intermission", true),
            (20, "Break music", true),
            (30, "Power play", false),
            (40, "Penalty", false),
            (50, "Away goal", false),
            (60, "Home goal", false),
        ];
        let ch1 = Channel {
            master: 1.0,
            duck: 1.0,
            curve: Curve::default(),
            output: None,
            lanes: music.iter().map(|&(l, n, r)| (l, Lane::new(n, r))).collect(),
        };
        let ch2 = Channel {
            master: 1.0,
            duck: 1.0,
            curve: Curve::default(),
            output: None,
            lanes: [(10, Lane::new("Crowd SFX", false))].into_iter().collect(),
        };
        Core { channels: [(1, ch1), (2, ch2)].into_iter().collect(), media: BTreeMap::new(), missing: BTreeSet::new(), hot: None }
    }

    fn lane(&mut self, a: Addr) -> Result<&mut Lane, u16> {
        self.channels.get_mut(&a.channel).and_then(|c| c.lanes.get_mut(&a.layer?)).ok_or(401u16)
    }

    fn clip(&self, clip: &str) -> Result<ClipInfo, u16> {
        self.media.get(clip).cloned().ok_or(404u16)
    }

    pub fn apply(&mut self, cmd: &Command, now: u64) -> Result<(Reply, Fx), u16> {
        let mut fx = Fx::default();
        let reply = match cmd {
            Command::LoadBg { addr, clip, seek, mix } => {
                self.lane(*addr)?;
                let info = self.clip(clip)?;
                let seek = self.seek_for(*addr, clip, *seek, info.length)?;
                self.lane(*addr)?.bg = Some(Cue { clip: clip.clone(), seek, mix: *mix });
                self.cued(*addr, true, &mut fx);
                Reply::Ok
            }
            Command::Play { addr, clip: Some(clip), seek, mix } => {
                self.lane(*addr)?;
                let info = self.clip(clip)?;
                let seek = self.seek_for(*addr, clip, *seek, info.length)?;
                let dip = self.dips(*addr, clip, true);
                let mix = mix.unwrap_or(0);
                if self.lane(*addr)?.fg.is_some() {
                    self.end(*addr, "REPLACED", if dip { mix / 2 } else { mix }, &mut fx);
                }
                let fg = Fg { clip: clip.clone(), length: info.length, start: seek, pos: seek, since: now, run: Run::Running };
                self.start(*addr, fg, mix, dip, now, &mut fx);
                Reply::Ok
            }
            Command::Play { addr, clip: None, mix, .. } => {
                let lane = self.lane(*addr)?;
                match lane.fg.as_ref().map(|f| f.run) {
                    Some(Run::Running) => {} // a double tap: nothing new to start
                    Some(_) => self.wake(*addr, mix.unwrap_or(FADE), now, &mut fx),
                    None => {
                        // A missing clip answers 404 and stays cued, so it plays once its file is back.
                        let clip = lane.bg.as_ref().ok_or(404u16)?.clip.clone();
                        let info = self.clip(&clip)?;
                        let cue = self.lane(*addr)?.bg.take().expect("cued");
                        let dip = self.dips(*addr, &cue.clip, false);
                        let fg = Fg { clip: cue.clip, length: info.length, start: cue.seek, pos: cue.seek, since: now, run: Run::Running };
                        self.start(*addr, fg, mix.or(cue.mix).unwrap_or(0), dip, now, &mut fx);
                    }
                }
                Reply::Ok
            }
            Command::Pause(addr) => {
                let lane = self.lane(*addr)?;
                let fg = lane.fg.as_mut().ok_or(403u16)?;
                if fg.run == Run::Running {
                    fg.settle(now);
                    fg.run = Run::Paused;
                    fx.ev("PAUSE", json!({"layer": addr.to_string(), "position": fg.pos}));
                    fx.audio.push(Audio::Pause { lane: *addr, fade: 0 });
                }
                Reply::Ok
            }
            Command::Resume(addr) => {
                let lane = self.lane(*addr)?;
                match lane.fg.as_ref().ok_or(403u16)?.run {
                    Run::Running => {}
                    _ => self.wake(*addr, 0, now, &mut fx),
                }
                Reply::Ok
            }
            Command::Stop { addr, mix } => {
                let fade = mix.unwrap_or(0);
                match addr.layer {
                    Some(_) => {
                        if self.lane(*addr)?.fg.is_some() {
                            self.end(*addr, "STOPPED", fade, &mut fx);
                            self.resume_covered(addr.channel, now, &mut fx);
                        }
                    }
                    None => {
                        let ch = self.channels.get(&addr.channel).ok_or(401u16)?;
                        let busy: Vec<u32> = ch.lanes.iter().rev().filter(|(_, l)| l.fg.is_some()).map(|(n, _)| *n).collect();
                        for l in busy {
                            self.end(Addr { channel: addr.channel, layer: Some(l) }, "STOPPED", fade, &mut fx);
                        }
                    }
                }
                Reply::Ok
            }
            Command::Clear(addr) => {
                if self.lane(*addr)?.fg.is_some() {
                    self.end(*addr, "CLEARED", 0, &mut fx);
                }
                if self.lane(*addr)?.bg.take().is_some() {
                    self.cued(*addr, false, &mut fx);
                }
                self.resume_covered(addr.channel, now, &mut fx);
                Reply::Ok
            }
            Command::Mixer { addr, prop, level, ms } => self.mixer(*addr, *prop, *level, *ms, &mut fx)?,
            Command::Curve { channel, curve } => {
                let ch = self.channels.get_mut(channel).ok_or(401u16)?;
                let Some(curve) = curve else { return Ok((Reply::One(ch.curve.name().into()), fx)) };
                if ch.curve != *curve {
                    ch.curve = *curve;
                    fx.ev("MIXER", json!({"channel": channel, "property": "CURVE", "curve": curve.name()}));
                    fx.audio.push(Audio::Curve { channel: *channel, curve: *curve });
                }
                Reply::Ok
            }
            Command::Queue { addr, op } => self.queue(*addr, op, &mut fx)?,
            Command::Start { addr, clip, ms: None } => {
                let lane = self.lane(*addr)?;
                Reply::One(lane.starts.get(clip).copied().unwrap_or(0).to_string())
            }
            Command::Start { addr, clip, ms: Some(ms) } => {
                self.lane(*addr)?;
                let info = self.clip(clip)?;
                if *ms >= info.length.max(1) {
                    return Err(403);
                }
                self.set_start(*addr, clip, *ms, &mut fx);
                // The song's start point moves wherever it waits on this lane: cued, and in Up next.
                let lane = self.lane(*addr)?;
                let mut cued = false;
                if let Some(c) = lane.bg.as_mut().filter(|c| c.clip == *clip && c.seek != *ms) {
                    c.seek = *ms;
                    cued = true;
                }
                let mut queued = false;
                for c in lane.queue.iter_mut().filter(|c| c.clip == *clip && c.seek != *ms) {
                    c.seek = *ms;
                    queued = true;
                }
                if cued {
                    self.cued(*addr, false, &mut fx);
                }
                if queued {
                    self.queue_event(*addr, &mut fx);
                }
                Reply::Ok
            }
            Command::Lane(op) => self.lane_op(op, &mut fx)?,
            Command::Cls(folder) => {
                let prefix = folder.as_deref().map(|f| format!("{}/", f.trim_end_matches('/')));
                Reply::List(
                    self.media
                        .iter()
                        .filter(|(c, _)| !is_spotify(c) && prefix.as_deref().is_none_or(|p| c.starts_with(p)))
                        .map(|(c, i)| format!("{} {}", crate::line::quote(c), i.length))
                        .collect(),
                )
            }
            Command::Cinf(clip) => {
                let i = self.clip(clip)?;
                let title = i.title.clone().unwrap_or_else(|| clip.rsplit(['/', ':']).next().unwrap_or(clip).to_string());
                Reply::One(json!({"clip": clip, "title": title, "artist": i.artist, "length": i.length}).to_string())
            }
            Command::Info(addr) => Reply::One(self.info(*addr, now)?.to_string()),
            // Session commands belong to the hub.
            _ => return Err(400),
        };
        Ok((reply, fx))
    }

    /// The `LOADBG` event for what a lane has cued. A Spotify cue that the operator cued (`take`), or that came
    /// from the queue while no other Spotify cue is hot, becomes the hot one: the audio edge holds it ready. The
    /// lane that was hot before hears that it no longer is.
    fn cued(&mut self, a: Addr, take: bool, fx: &mut Fx) {
        let bg = self.channels[&a.channel].lanes[&a.layer.expect("lane")].bg.clone();
        let mut cooled = None;
        if let Some(c) = bg.as_ref().filter(|c| is_spotify(&c.clip)) {
            let free = self.hot.is_none_or(|h| h == a || !self.spotify_cue(h));
            if take || free {
                cooled = self.hot.replace(a).filter(|h| *h != a && self.spotify_cue(*h));
                fx.audio.push(Audio::Cue { lane: a, clip: c.clip.clone(), from: c.seek });
            }
        }
        self.loadbg_event(a, fx);
        if let Some(h) = cooled {
            self.loadbg_event(h, fx);
        }
    }

    fn loadbg_event(&self, a: Addr, fx: &mut Fx) {
        let lane = &self.channels[&a.channel].lanes[&a.layer.expect("lane")];
        match &lane.bg {
            Some(c) => {
                let mut body = json!({"layer": a.to_string(), "clip": c.clip, "seek": c.seek, "hot": !is_spotify(&c.clip) || self.hot == Some(a)});
                self.mark(&mut body, &c.clip);
                fx.ev("LOADBG", body)
            }
            None => fx.ev("LOADBG", json!({"layer": a.to_string(), "clip": null})),
        }
    }

    /// Has lane `a` a Spotify cue?
    fn spotify_cue(&self, a: Addr) -> bool {
        self.channels.get(&a.channel).and_then(|c| c.lanes.get(&a.layer?)).and_then(|l| l.bg.as_ref()).is_some_and(|c| is_spotify(&c.clip))
    }

    /// Would starting `clip` in lane `a` dip? Only one Spotify track can sound at a time, so a Spotify track that
    /// starts while another plays (in this lane too, when `here`) cannot mix with it: the other fades out over
    /// half the MIX, then the new one fades in over the other half.
    fn dips(&self, a: Addr, clip: &str, here: bool) -> bool {
        is_spotify(clip)
            && self.channels.iter().any(|(c, ch)| {
                ch.lanes.iter().any(|(n, l)| {
                    let other = Addr { channel: *c, layer: Some(*n) } != a;
                    (here || other) && l.fg.as_ref().is_some_and(|f| f.run == Run::Running && is_spotify(&f.clip))
                })
            })
    }

    /// For a dip: a Spotify track playing on another channel ends, as covering does on this one.
    fn end_spotify_elsewhere(&mut self, a: Addr, fade: u64, fx: &mut Fx) {
        let others: Vec<Addr> = self
            .channels
            .iter()
            .filter(|(c, _)| **c != a.channel)
            .flat_map(|(c, ch)| {
                ch.lanes
                    .iter()
                    .filter(|(_, l)| l.fg.as_ref().is_some_and(|f| f.run == Run::Running && is_spotify(&f.clip)))
                    .map(|(n, _)| Addr { channel: *c, layer: Some(*n) })
            })
            .collect();
        for o in others {
            self.end(o, "REPLACED", fade, fx);
        }
    }

    fn queue_event(&self, a: Addr, fx: &mut Fx) {
        let lane = &self.channels[&a.channel].lanes[&a.layer.expect("lane")];
        fx.ev("QUEUE", json!({"layer": a.to_string(), "queue": self.queue_json(&lane.queue), "history": history_json(&lane.history)}));
    }

    /// Start `fg` in lane `a`: lanes below it are covered, lanes above it end.
    /// With `dip`, the MIX is halved: the others fade out over one half, this one fades in over the other.
    fn start(&mut self, a: Addr, mut fg: Fg, mix: u64, dip: bool, now: u64, fx: &mut Fx) {
        let layer = a.layer.expect("lane");
        let mix = if dip { mix / 2 } else { mix };
        self.cover(a, mix, dip, now, fx);
        if dip {
            self.end_spotify_elsewhere(a, mix, fx);
        }
        fg.since = now;
        fg.run = Run::Running;
        let mut ev = json!({"layer": a.to_string(), "clip": fg.clip, "position": fg.pos, "length": fg.length});
        if dip {
            ev["mix"] = "dip".into();
        }
        fx.ev("PLAY", ev);
        fx.audio.push(Audio::Start { lane: a, clip: fg.clip.clone(), from: fg.pos, fade_in: mix });
        self.channels.get_mut(&a.channel).expect("channel").lanes.get_mut(&layer).expect("lane").fg = Some(fg);
    }

    /// Before lane `a` sounds: end the lanes above it and cover the sounding lanes below it.
    fn cover(&mut self, a: Addr, mix: u64, dip: bool, now: u64, fx: &mut Fx) {
        let layer = a.layer.expect("lane");
        let ch = &self.channels[&a.channel];
        let others: Vec<(u32, bool, bool, bool)> = ch
            .lanes
            .iter()
            .rev()
            .filter(|(n, l)| **n != layer && l.fg.is_some())
            .map(|(n, l)| (*n, l.fg.as_ref().is_some_and(Fg::sounding), l.resume, l.fg.as_ref().is_some_and(|f| is_spotify(&f.clip))))
            .collect();
        for (n, sounding, resume, spotify) in others {
            let other = Addr { channel: a.channel, layer: Some(n) };
            if n > layer {
                self.end(other, "REPLACED", mix, fx);
            } else if sounding && resume {
                let fg = self.lane(other).expect("lane").fg.as_mut().expect("fg");
                fg.settle(now);
                fg.run = Run::Suspended { paused: fg.run == Run::Paused };
                fx.ev("SUSPEND", json!({"layer": other.to_string(), "clip": fg.clip, "position": fg.pos}));
                // In a dip the Spotify track must be out of the way quickly: no longer than the dip's half.
                fx.audio.push(Audio::Pause { lane: other, fade: if dip && spotify { mix } else { mix.max(FADE) } });
            } else if sounding {
                self.end(other, "REPLACED", mix, fx);
            }
        }
    }

    /// Let a paused or suspended lane sound again, covering the rest as a start does.
    fn wake(&mut self, a: Addr, fade_in: u64, now: u64, fx: &mut Fx) {
        let clip = self.lane(a).expect("lane").fg.as_ref().expect("fg").clip.clone();
        let dip = self.dips(a, &clip, false);
        let fade_in = if dip { fade_in / 2 } else { fade_in };
        self.cover(a, fade_in, dip, now, fx);
        if dip {
            self.end_spotify_elsewhere(a, fade_in, fx);
        }
        let fg = self.lane(a).expect("lane").fg.as_mut().expect("fg");
        fg.since = now;
        fg.run = Run::Running;
        let mut ev = json!({"layer": a.to_string(), "clip": fg.clip, "position": fg.pos});
        if dip {
            ev["mix"] = "dip".into();
        }
        fx.ev("RESUME", ev);
        fx.audio.push(Audio::Resume { lane: a, fade_in });
    }

    /// End lane `a`'s song: Played and the next cue, except after CLEAR.
    fn end(&mut self, a: Addr, reason: &str, fade: u64, fx: &mut Fx) {
        let lane = self.lane(a).expect("lane");
        let Some(fg) = lane.fg.take() else { return };
        fx.ev("END", json!({"layer": a.to_string(), "clip": fg.clip, "reason": reason}));
        fx.audio.push(Audio::Stop { lane: a, fade });
        if reason == "CLEARED" {
            return;
        }
        // Played keeps where the song was cued from, not where it stopped.
        lane.history.insert(0, Cue { clip: fg.clip, seek: fg.start, mix: None });
        if lane.bg.is_none() {
            if let Some(next) = lane.queue.pop_front() {
                lane.bg = Some(next);
                self.cued(a, false, fx);
            }
        }
        self.queue_event(a, fx);
    }

    /// Once nothing on the channel sounds, the highest suspended lane comes back.
    fn resume_covered(&mut self, channel: u32, now: u64, fx: &mut Fx) {
        let Some(ch) = self.channels.get(&channel) else { return };
        if ch.lanes.values().any(|l| l.fg.as_ref().is_some_and(Fg::sounding)) {
            return;
        }
        let top = ch.lanes.iter().rev().find(|(_, l)| matches!(l.fg.as_ref().map(|f| f.run), Some(Run::Suspended { .. }))).map(|(n, _)| *n);
        if let Some(n) = top {
            let a = Addr { channel, layer: Some(n) };
            let fg = self.lane(a).expect("lane").fg.as_mut().expect("fg");
            let Run::Suspended { paused } = fg.run else { unreachable!() };
            fg.since = now;
            fg.run = if paused { Run::Paused } else { Run::Running };
            fx.ev("RESUME", json!({"layer": a.to_string(), "clip": fg.clip, "position": fg.pos}));
            if !paused {
                fx.audio.push(Audio::Resume { lane: a, fade_in: FADE });
            }
        }
    }

    /// Songs that reached their end by `now`.
    pub fn tick(&mut self, now: u64) -> Fx {
        let mut fx = Fx::default();
        let done: Vec<Addr> = self
            .channels
            .iter()
            .flat_map(|(c, ch)| {
                ch.lanes
                    .iter()
                    .filter(|(_, l)| l.fg.as_ref().is_some_and(|f| f.run == Run::Running && f.position(now) >= f.length))
                    .map(|(n, _)| Addr { channel: *c, layer: Some(*n) })
            })
            .collect();
        for a in done {
            self.end(a, "FINISHED", 0, &mut fx);
            self.resume_covered(a.channel, now, &mut fx);
        }
        fx
    }

    /// The song in a lane failed to play (from the audio engine): it ends, and the next is cued but not started.
    pub fn failed(&mut self, a: Addr, now: u64) -> Fx {
        let mut fx = Fx::default();
        if self.lane(a).is_ok_and(|l| l.fg.is_some()) {
            self.end(a, "FAILED", 0, &mut fx);
            self.resume_covered(a.channel, now, &mut fx);
        }
        fx
    }

    /// A Spotify track could not play (Spotify said so after it started): the lanes playing it fail.
    pub fn spotify_failed(&mut self, clip: &str, now: u64) -> Fx {
        let lanes: Vec<Addr> = self
            .channels
            .iter()
            .flat_map(|(c, ch)| {
                ch.lanes
                    .iter()
                    .filter(|(_, l)| l.fg.as_ref().is_some_and(|f| f.clip == clip && f.sounding()))
                    .map(|(n, _)| Addr { channel: *c, layer: Some(*n) })
            })
            .collect();
        let mut fx = Fx::default();
        for a in lanes {
            let f = self.failed(a, now);
            fx.events.extend(f.events);
            fx.audio.extend(f.audio);
        }
        fx
    }

    /// The sound output of a channel changed (from the audio edge): `OUTPUT` when it is news.
    pub fn set_output(&mut self, channel: u32, state: &str, error: Option<String>) -> Fx {
        let mut fx = Fx::default();
        let Some(ch) = self.channels.get_mut(&channel) else { return fx };
        let new = OutputState { state: state.into(), error };
        if ch.output.as_ref() != Some(&new) {
            fx.ev("OUTPUT", json!({"channel": channel, "output": new.state, "error": new.error}));
            ch.output = Some(new);
        }
        fx
    }

    /// What the audio engine needs to sound as the core says, after it lost its output: the playing lanes from
    /// where they are now, and the paused ones paused there. Suspended lanes stay silent.
    pub fn replay(&self, channel: u32, now: u64) -> Vec<Audio> {
        let Some(ch) = self.channels.get(&channel) else { return Vec::new() };
        let mut audio = Vec::new();
        for (n, l) in &ch.lanes {
            let Some(fg) = l.fg.as_ref().filter(|f| f.sounding()) else { continue };
            let lane = Addr { channel, layer: Some(*n) };
            let paused = fg.run == Run::Paused;
            audio.push(Audio::Start { lane, clip: fg.clip.clone(), from: fg.position(now), fade_in: if paused { 0 } else { FADE } });
            if paused {
                audio.push(Audio::Pause { lane, fade: 0 });
            }
        }
        audio
    }

    /// The lanes playing now and where they are, for `TIME` events.
    pub fn running(&self, now: u64) -> Vec<(Addr, u64)> {
        self.channels
            .iter()
            .flat_map(|(c, ch)| {
                ch.lanes.iter().filter_map(move |(n, l)| {
                    l.fg.as_ref().filter(|f| f.run == Run::Running).map(|f| (Addr { channel: *c, layer: Some(*n) }, f.position(now)))
                })
            })
            .collect()
    }

    fn mixer(&mut self, a: Addr, prop: MixerProp, level: Option<f64>, ms: u64, fx: &mut Fx) -> Result<Reply, u16> {
        let now_level = match prop {
            MixerProp::Volume => &mut self.lane(a)?.volume,
            MixerProp::Duck => &mut self.channels.get_mut(&a.channel).ok_or(401u16)?.duck,
            MixerProp::MasterVolume => &mut self.channels.get_mut(&a.channel).ok_or(401u16)?.master,
        };
        let Some(level) = level else { return Ok(Reply::One(format!("{:?}", *now_level))) };
        *now_level = level;
        let property = match prop {
            MixerProp::Duck => "DUCK",
            MixerProp::Volume => "VOLUME",
            MixerProp::MasterVolume => "MASTERVOLUME",
        };
        let mut body = json!({"channel": a.channel});
        if a.layer.is_some() {
            body["layer"] = a.to_string().into();
        }
        body["property"] = property.into();
        body["level"] = level.into();
        body["duration"] = ms.into();
        fx.ev("MIXER", body);
        fx.audio.push(Audio::Level { target: a, prop, level, ms });
        Ok(Reply::Ok)
    }

    fn queue(&mut self, a: Addr, op: &QueueOp, fx: &mut Fx) -> Result<Reply, u16> {
        self.lane(a)?;
        match op {
            QueueOp::Add { clip, seek, at } => {
                let info = self.clip(clip)?;
                if let Some(n) = at {
                    let len = self.lane(a)?.queue.len();
                    if *n < 1 || *n > len + 1 {
                        return Err(403);
                    }
                }
                let seek = self.seek_for(a, clip, *seek, info.length)?;
                let cue = Cue { clip: clip.clone(), seek, mix: None };
                let lane = self.lane(a)?;
                if lane.bg.is_none() {
                    lane.bg = Some(cue);
                    self.cued(a, true, fx);
                } else {
                    let n = at.map(|n| n - 1).unwrap_or(lane.queue.len());
                    lane.queue.insert(n, cue);
                    self.queue_event(a, fx);
                }
            }
            QueueOp::Remove(n) => {
                let lane = self.lane(a)?;
                if *n < 1 || *n > lane.queue.len() {
                    return Err(403);
                }
                lane.queue.remove(n - 1);
                self.queue_event(a, fx);
            }
            QueueOp::Move(n, m) => {
                let lane = self.lane(a)?;
                let len = lane.queue.len();
                if *n < 1 || *n > len || *m < 1 || *m > len {
                    return Err(403);
                }
                let c = lane.queue.remove(n - 1).expect("in range");
                lane.queue.insert(m - 1, c);
                self.queue_event(a, fx);
            }
            QueueOp::Next => {
                let lane = self.lane(a)?;
                if lane.fg.is_some() {
                    return Err(403);
                }
                if lane.bg.is_none() && lane.queue.is_empty() {
                    return Err(404);
                }
                if let Some(c) = lane.bg.take() {
                    lane.history.insert(0, c);
                }
                lane.bg = lane.queue.pop_front();
                self.cued(a, true, fx);
                self.queue_event(a, fx);
            }
            QueueOp::Prev => {
                let lane = self.lane(a)?;
                if lane.fg.is_some() {
                    return Err(403);
                }
                if lane.history.is_empty() {
                    return Err(404);
                }
                let back = lane.history.remove(0);
                if let Some(c) = lane.bg.take() {
                    lane.queue.push_front(c);
                }
                lane.bg = Some(back);
                self.cued(a, true, fx);
                self.queue_event(a, fx);
            }
            QueueOp::List => {
                let lane = self.lane(a)?;
                return Ok(Reply::List(lane.queue.iter().map(|c| format!("{} {}", crate::line::quote(&c.clip), c.seek)).collect()));
            }
            QueueOp::History => {
                let lane = self.lane(a)?;
                return Ok(Reply::List(lane.history.iter().map(|c| crate::line::quote(&c.clip)).collect()));
            }
        }
        Ok(Reply::Ok)
    }

    fn lane_op(&mut self, op: &LaneOp, fx: &mut Fx) -> Result<Reply, u16> {
        let lane_event = |a: Addr, l: &Lane, fx: &mut Fx| {
            fx.ev("LANE", json!({"layer": a.to_string(), "name": l.name, "resume": l.resume, "volume": l.volume}));
        };
        match op {
            LaneOp::List(channel) => {
                if let Some(c) = channel {
                    self.channels.get(c).ok_or(401u16)?;
                }
                let mut lines = Vec::new();
                for (c, ch) in self.channels.iter().filter(|(c, _)| channel.is_none_or(|w| w == **c)) {
                    for (n, l) in &ch.lanes {
                        lines.push(format!("{c}-{n} {} RESUME {}", crate::line::quote(&l.name), if l.resume { "ON" } else { "OFF" }));
                    }
                }
                Ok(Reply::List(lines))
            }
            LaneOp::Add { addr, name, resume } => {
                let name = Core::lane_name(name)?;
                let layer = addr.layer.expect("a lane");
                let ch = self.channels.get_mut(&addr.channel).ok_or(401u16)?;
                if layer == 0 || ch.lanes.contains_key(&layer) {
                    return Err(403);
                }
                let l = Lane::new(&name, *resume);
                lane_event(*addr, &l, fx);
                ch.lanes.insert(layer, l);
                Ok(Reply::Ok)
            }
            LaneOp::Remove(addr) => {
                let lane = self.lane(*addr)?;
                if lane.fg.is_some() {
                    return Err(403); // not while it plays, is paused or is covered
                }
                self.channels.get_mut(&addr.channel).expect("channel").lanes.remove(&addr.layer.expect("a lane"));
                if self.hot == Some(*addr) {
                    self.hot = None;
                }
                fx.ev("LANE", json!({"layer": addr.to_string(), "removed": true}));
                Ok(Reply::Ok)
            }
            LaneOp::Set { addr, name, resume } => {
                let name = name.as_deref().map(Core::lane_name).transpose()?;
                let lane = self.lane(*addr)?;
                let before = (lane.name.clone(), lane.resume);
                if let Some(n) = name {
                    lane.name = n;
                }
                if let Some(r) = resume {
                    lane.resume = *r;
                }
                if (lane.name.clone(), lane.resume) != before {
                    lane_event(*addr, lane, fx);
                }
                Ok(Reply::Ok)
            }
        }
    }

    fn lane_json(&self, a: Addr, l: &Lane, now: u64) -> Value {
        let fg = |want: bool| {
            l.fg.as_ref()
                .filter(|f| f.sounding() == want)
                .map(|f| json!({"clip": f.clip, "position": f.position(now), "length": f.length, "paused": f.run != Run::Running}))
        };
        json!({
            "name": l.name,
            "resume": l.resume,
            "volume": l.volume,
            "foreground": fg(true),
            "suspended": fg(false),
            "background": l.bg.as_ref().map(|c| {
                let mut b = json!({"clip": c.clip, "seek": c.seek, "length": self.media.get(&c.clip).map(|i| i.length), "hot": !is_spotify(&c.clip) || self.hot == Some(a)});
                self.mark(&mut b, &c.clip);
                b
            }),
            "queue": self.queue_json(&l.queue),
            "history": history_json(&l.history),
            "starts": l.starts,
        })
    }

    fn channel_json(&self, c: u32, ch: &Channel, now: u64) -> Value {
        let layers: Map<String, Value> =
            ch.lanes.iter().map(|(n, l)| (n.to_string(), self.lane_json(Addr { channel: c, layer: Some(*n) }, l, now))).collect();
        let mut v = json!({"mastervolume": ch.master, "duck": ch.duck, "curve": ch.curve.name(), "layers": layers});
        if let Some(o) = &ch.output {
            v["output"] = json!({"state": o.state, "error": o.error});
        }
        v
    }

    /// `"missing": true` on a cue whose file is gone; nothing otherwise, so the usual JSON stays as it was.
    fn mark(&self, body: &mut Value, clip: &str) {
        if self.missing.contains(clip) {
            body["missing"] = true.into();
        }
    }

    fn queue_json(&self, q: &VecDeque<Cue>) -> Value {
        q.iter()
            .map(|c| {
                let mut b = json!({"clip": c.clip, "seek": c.seek});
                self.mark(&mut b, &c.clip);
                b
            })
            .collect()
    }

    /// The media scanner saw the folder change: the index follows, a `MEDIA` event tells the screens, and lanes
    /// holding a clip that was renamed, went missing or came back send `LOADBG` and `QUEUE` again.
    pub fn media_changed(&mut self, ch: &MediaChange) -> Fx {
        let mut fx = Fx::default();
        if ch.is_empty() {
            return fx;
        }
        fx.ev(
            "MEDIA",
            json!({
                "added": ch.added.iter().map(|(c, _)| c).collect::<Vec<_>>(),
                "removed": ch.removed,
                "renamed": ch.renamed.iter().map(|(from, to)| json!({"from": from, "to": to})).collect::<Vec<_>>(),
            }),
        );
        let mut touched = BTreeSet::new();
        for (old, new) in &ch.renamed {
            self.rename_clip(old, new);
            touched.insert(new.clone());
        }
        for (clip, info) in &ch.added {
            self.media.insert(clip.clone(), info.clone());
            if self.missing.remove(clip) {
                touched.insert(clip.clone());
            }
        }
        for clip in &ch.removed {
            self.clip_missing(clip);
            touched.insert(clip.clone());
        }
        for (c, ch) in &self.channels {
            for (n, l) in &ch.lanes {
                let a = Addr { channel: *c, layer: Some(*n) };
                if l.bg.as_ref().is_some_and(|b| touched.contains(&b.clip)) {
                    self.loadbg_event(a, &mut fx);
                }
                if l.queue.iter().chain(&l.history).any(|q| touched.contains(&q.clip)) {
                    self.queue_event(a, &mut fx);
                }
            }
        }
        fx
    }

    /// A file was renamed or moved: the clip takes the new name, and so does every lane that holds it (playing,
    /// cued, queued or played). A clip that was missing is found again.
    pub fn rename_clip(&mut self, old: &str, new: &str) {
        if let Some(info) = self.media.remove(old) {
            self.media.insert(new.into(), info);
        }
        if self.missing.remove(old) {
            self.missing.remove(new);
        }
        let follow = |clip: &mut String| {
            if clip == old {
                *clip = new.into();
            }
        };
        for l in self.channels.values_mut().flat_map(|c| c.lanes.values_mut()) {
            if let Some(f) = &mut l.fg {
                follow(&mut f.clip);
            }
            for q in l.bg.iter_mut().chain(&mut l.queue).chain(&mut l.history) {
                follow(&mut q.clip);
            }
            // The start point goes with the song.
            if let Some(ms) = l.starts.remove(old) {
                l.starts.insert(new.into(), ms);
            }
        }
    }

    /// A file is gone: the clip leaves the index (CLS, CINF), and lanes that hold it report it missing. Playing
    /// it answers 404; a song already playing is left to the audio engine.
    pub fn clip_missing(&mut self, clip: &str) {
        if self.media.remove(clip).is_some() {
            self.missing.insert(clip.into());
        }
    }

    /// The state for SUBSCRIBE and INFO: everything, a channel or a lane.
    pub fn info(&self, a: Option<Addr>, now: u64) -> Result<Value, u16> {
        match a {
            None => {
                let chans: Map<String, Value> = self.channels.iter().map(|(c, ch)| (c.to_string(), self.channel_json(*c, ch, now))).collect();
                Ok(json!({"channels": chans}))
            }
            Some(Addr { channel, layer: None }) => {
                let ch = self.channels.get(&channel).ok_or(401u16)?;
                Ok(self.channel_json(channel, ch, now))
            }
            Some(a @ Addr { channel, layer: Some(l) }) => {
                let lane = self.channels.get(&channel).and_then(|c| c.lanes.get(&l)).ok_or(401u16)?;
                Ok(self.lane_json(a, lane, now))
            }
        }
    }
}

fn history_json(h: &[Cue]) -> Value {
    h.iter().map(|c| json!({"clip": c.clip})).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn core() -> Core {
        let mut c = Core::new();
        for (n, len) in [("goals/a", 100_000), ("goals/b", 90_000), ("pause/p", 200_000)] {
            c.media.insert(n.into(), ClipInfo { length: len, title: None, artist: None });
        }
        c
    }
    fn at(layer: u32) -> Addr {
        Addr { channel: 1, layer: Some(layer) }
    }
    fn names(fx: &Fx) -> Vec<&str> {
        fx.events.iter().map(|e| e.name).collect()
    }
    fn play(clip: &str, layer: u32) -> Command {
        Command::Play { addr: at(layer), clip: Some(clip.into()), seek: None, mix: None }
    }

    #[test]
    fn a_goal_covers_the_pause_music_and_it_comes_back() {
        let mut c = core();
        c.apply(&play("pause/p", 20), 0).unwrap();
        let (_, fx) = c.apply(&play("goals/a", 60), 5_000).unwrap();
        assert_eq!(names(&fx), ["SUSPEND", "PLAY"]);
        assert!(fx.audio.contains(&Audio::Pause { lane: at(20), fade: FADE }));
        let fx = c.tick(105_000);
        assert_eq!(names(&fx), ["END", "QUEUE", "RESUME"]);
        assert_eq!(fx.events[2].body["position"], 5_000, "the break music comes back where it was");
        assert_eq!(c.running(106_000), [(at(20), 6_000)]);
    }

    #[test]
    fn starting_a_lower_lane_ends_the_ones_above() {
        let mut c = core();
        c.apply(&play("goals/a", 60), 0).unwrap();
        let (_, fx) = c.apply(&play("pause/p", 20), 1_000).unwrap();
        assert_eq!(names(&fx), ["END", "QUEUE", "PLAY"]);
        assert_eq!(fx.events[0].body["reason"], "REPLACED");
    }

    #[test]
    fn lanes_that_end_when_covered_act_as_equals() {
        let mut c = core();
        c.apply(&play("goals/a", 40), 0).unwrap();
        let (_, fx) = c.apply(&play("goals/b", 60), 1_000).unwrap();
        assert_eq!(names(&fx), ["END", "QUEUE", "PLAY"], "the penalty song ends under the goal song");
        assert!(c.running(2_000).iter().all(|(a, _)| a.layer == Some(60)));
    }

    #[test]
    fn stop_on_the_channel_ends_everything_suspended_too() {
        let mut c = core();
        c.apply(&play("pause/p", 20), 0).unwrap();
        c.apply(&play("goals/a", 60), 1_000).unwrap();
        let (_, fx) = c.apply(&Command::Stop { addr: Addr { channel: 1, layer: None }, mix: Some(800) }, 2_000).unwrap();
        assert_eq!(fx.events.iter().filter(|e| e.name == "END").count(), 2);
        assert!(!names(&fx).contains(&"RESUME"));
        assert!(c.running(3_000).is_empty());
    }

    #[test]
    fn queue_next_and_prev() {
        let mut c = core();
        let q = |op| Command::Queue { addr: at(60), op };
        c.apply(&q(QueueOp::Add { clip: "goals/a".into(), seek: None, at: None }), 0).unwrap();
        c.apply(&q(QueueOp::Add { clip: "goals/b".into(), seek: None, at: None }), 0).unwrap();
        assert_eq!(c.channels[&1].lanes[&60].bg.as_ref().unwrap().clip, "goals/a", "the first add is cued at once");
        c.apply(&q(QueueOp::Next), 0).unwrap();
        assert_eq!(c.channels[&1].lanes[&60].bg.as_ref().unwrap().clip, "goals/b");
        let (_, fx) = c.apply(&q(QueueOp::Prev), 0).unwrap();
        assert_eq!(names(&fx), ["LOADBG", "QUEUE"]);
        assert_eq!(c.channels[&1].lanes[&60].bg.as_ref().unwrap().clip, "goals/a");
        c.apply(&Command::Play { addr: at(60), clip: None, seek: None, mix: None }, 0).unwrap();
        assert_eq!(c.apply(&q(QueueOp::Next), 0).unwrap_err(), 403, "not while playing");
    }

    #[test]
    fn clear_sends_an_empty_cue_and_keeps_the_queue() {
        let mut c = core();
        c.apply(&Command::LoadBg { addr: at(60), clip: "goals/a".into(), seek: None, mix: None }, 0).unwrap();
        c.apply(&Command::Queue { addr: at(60), op: QueueOp::Add { clip: "goals/b".into(), seek: None, at: None } }, 0).unwrap();
        let (_, fx) = c.apply(&Command::Clear(at(60)), 0).unwrap();
        assert_eq!(names(&fx), ["LOADBG"]);
        assert_eq!(fx.events[0].body["clip"], Value::Null);
        assert_eq!(c.channels[&1].lanes[&60].queue.len(), 1);
    }

    #[test]
    fn a_renamed_clip_is_followed_by_the_lanes() {
        let mut c = core();
        let q = |clip: &str| Command::Queue { addr: at(60), op: QueueOp::Add { clip: clip.into(), seek: None, at: None } };
        c.apply(&play("goals/b", 60), 0).unwrap();
        c.apply(&q("goals/a"), 0).unwrap();
        c.apply(&q("goals/a"), 0).unwrap();
        c.apply(&Command::Start { addr: at(60), clip: "goals/a".into(), ms: Some(5_000) }, 0).unwrap();
        let fx = c.media_changed(&MediaChange { renamed: vec![("goals/a".into(), "goals/new".into())], ..Default::default() });
        assert_eq!(names(&fx), ["MEDIA", "LOADBG", "QUEUE"]);
        assert_eq!(fx.events[0].body["renamed"], json!([{"from": "goals/a", "to": "goals/new"}]));
        let lane = &c.channels[&1].lanes[&60];
        assert_eq!(lane.bg.as_ref().unwrap().clip, "goals/new");
        assert_eq!(lane.queue[0].clip, "goals/new");
        assert!(c.media.contains_key("goals/new") && !c.media.contains_key("goals/a"));
        assert_eq!(lane.starts, BTreeMap::from([("goals/new".to_string(), 5_000)]), "the start point goes with the song");
        // The playing song follows too, and goes to Played under its new name.
        c.rename_clip("goals/b", "goals/b2");
        c.tick(90_000);
        assert_eq!(c.channels[&1].lanes[&60].history[0].clip, "goals/b2");
    }

    #[test]
    fn a_missing_clip_stays_cued_answers_404_and_comes_back() {
        let mut c = core();
        c.apply(&Command::LoadBg { addr: at(60), clip: "goals/a".into(), seek: None, mix: None }, 0).unwrap();
        c.apply(&Command::Queue { addr: at(60), op: QueueOp::Add { clip: "goals/a".into(), seek: None, at: None } }, 0).unwrap();
        let fx = c.media_changed(&MediaChange { removed: vec!["goals/a".into()], ..Default::default() });
        assert_eq!(names(&fx), ["MEDIA", "LOADBG", "QUEUE"]);
        assert_eq!(fx.events[1].body["missing"], true);
        assert_eq!(fx.events[2].body["queue"][0]["missing"], true);
        assert_eq!(c.apply(&Command::Play { addr: at(60), clip: None, seek: None, mix: None }, 0).unwrap_err(), 404);
        assert_eq!(c.apply(&play("goals/a", 50), 0).unwrap_err(), 404);
        assert_eq!(c.apply(&Command::Cinf("goals/a".into()), 0).unwrap_err(), 404);
        assert!(c.channels[&1].lanes[&60].bg.is_some(), "the cue stays");
        // Found again under a new name: no longer missing, and it plays.
        let info = ClipInfo { length: 100_000, title: None, artist: None };
        c.media_changed(&MediaChange {
            added: vec![("goals/a2".into(), info)],
            renamed: vec![("goals/a".into(), "goals/a2".into())],
            ..Default::default()
        });
        assert!(c.missing.is_empty());
        let info = c.info(Some(at(60)), 0).unwrap();
        assert_eq!(info["background"], json!({"clip": "goals/a2", "seek": 0, "length": 100_000, "hot": true}));
        c.apply(&Command::Play { addr: at(60), clip: None, seek: None, mix: None }, 0).unwrap();
        assert_eq!(c.running(1_000), [(at(60), 1_000)]);
    }

    #[test]
    fn the_curve_is_a_channel_setting() {
        let mut c = core();
        let curve = |curve| Command::Curve { channel: 1, curve };
        assert_eq!(c.apply(&curve(None), 0).unwrap().0, Reply::One("SQUARE".into()), "SQUARE by default");
        let (_, fx) = c.apply(&curve(Some(Curve::Log)), 0).unwrap();
        assert_eq!(fx.events[0].body, *json!({"channel": 1, "property": "CURVE", "curve": "LOG"}).as_object().unwrap());
        assert_eq!(fx.audio, [Audio::Curve { channel: 1, curve: Curve::Log }]);
        assert_eq!(c.apply(&curve(None), 0).unwrap().0, Reply::One("LOG".into()));
        assert!(c.apply(&curve(Some(Curve::Log)), 0).unwrap().1.events.is_empty(), "no news");
        assert_eq!(c.info(None, 0).unwrap()["channels"]["1"]["curve"], "LOG");
        assert_eq!(c.info(None, 0).unwrap()["channels"]["2"]["curve"], "SQUARE", "per channel");
        assert_eq!(c.apply(&Command::Curve { channel: 9, curve: None }, 0).unwrap_err(), 401);
    }

    #[test]
    fn the_curves_map_levels_to_gain() {
        let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
        for cv in [Curve::Linear, Curve::Square, Curve::Log] {
            assert_eq!(cv.gain(0.0), 0.0, "{cv:?}: 0 is silence");
            assert!(close(cv.gain(1.0), 1.0), "{cv:?}: 1 is as recorded");
        }
        assert!(close(Curve::Linear.gain(0.5), 0.5) && close(Curve::Linear.gain(2.0), 2.0));
        assert!(close(Curve::Square.gain(0.5), 0.25) && close(Curve::Square.gain(2.0), 4.0));
        assert!(close(Curve::Log.gain(0.5), 10f64.powf(-1.5)), "-30 dB");
        assert!(close(Curve::Log.gain(0.9), 10f64.powf(-0.3)), "-6 dB");
        assert!(close(Curve::Log.gain(0.001), 10f64.powf(-2.997)), "just above 0 is about -60 dB");
        assert!(close(Curve::Log.gain(1.5), 2.25) && close(Curve::Log.gain(2.0), 4.0), "above 1 as SQUARE");
        let mut last = -1.0;
        for i in 0..=200 {
            let g = Curve::Log.gain(i as f64 / 100.0);
            assert!(g > last, "LOG rises all the way, at {i}");
            last = g;
        }
    }

    #[test]
    fn the_output_is_news_once_and_replays_what_should_sound() {
        let mut c = core();
        assert_eq!(names(&c.set_output(1, "ok", None)), ["OUTPUT"]);
        assert!(c.set_output(1, "ok", None).events.is_empty(), "no news");
        assert_eq!(c.info(Some(Addr { channel: 1, layer: None }), 0).unwrap()["output"], json!({"state": "ok", "error": null}));
        c.apply(&play("pause/p", 20), 0).unwrap();
        c.apply(&play("goals/a", 60), 1_000).unwrap();
        c.apply(&Command::Pause(at(60)), 3_000).unwrap();
        assert_eq!(
            c.replay(1, 9_000),
            [Audio::Start { lane: at(60), clip: "goals/a".into(), from: 2_000, fade_in: 0 }, Audio::Pause { lane: at(60), fade: 0 }],
            "the suspended break music stays silent"
        );
    }

    #[test]
    fn a_start_point_is_per_song_per_lane_and_defaults_from_the_last_one() {
        let mut c = core();
        let load = |layer, seek| Command::LoadBg { addr: at(layer), clip: "goals/a".into(), seek, mix: None };
        let (_, fx) = c.apply(&load(60, Some(24_000)), 0).unwrap();
        assert_eq!(names(&fx), ["LOADBG"], "the cue says the start point");
        c.apply(&Command::Clear(at(60)), 0).unwrap();
        let (_, fx) = c.apply(&load(60, None), 0).unwrap();
        assert_eq!(names(&fx), ["LOADBG"]);
        assert_eq!(fx.events[0].body["seek"], 24_000, "from the last one used on this lane");
        c.apply(&load(50, None), 0).unwrap();
        assert_eq!(c.channels[&1].lanes[&50].bg.as_ref().unwrap().seek, 0, "another lane has its own");
        let q = Command::Queue { addr: at(60), op: QueueOp::Add { clip: "goals/a".into(), seek: None, at: None } };
        c.apply(&q, 0).unwrap();
        assert_eq!(c.channels[&1].lanes[&60].queue[0].seek, 24_000);
        // START moves it, and the song where it waits on the lane.
        let start = |ms| Command::Start { addr: at(60), clip: "goals/a".into(), ms };
        let (_, fx) = c.apply(&start(Some(30_000)), 0).unwrap();
        assert_eq!(names(&fx), ["START", "LOADBG", "QUEUE"]);
        assert_eq!(c.apply(&start(None), 0).unwrap().0, Reply::One("30000".into()));
        assert_eq!(c.apply(&start(Some(100_000)), 0).unwrap_err(), 403, "past the end");
        assert_eq!(c.apply(&Command::Start { addr: at(60), clip: "nope".into(), ms: Some(1) }, 0).unwrap_err(), 404);
        // PLAY with a clip and no SEEK starts there too.
        c.apply(&Command::Play { addr: at(60), clip: Some("goals/a".into()), seek: None, mix: None }, 0).unwrap();
        assert_eq!(c.running(1_000), [(at(60), 31_000)]);
        assert_eq!(c.info(Some(at(60)), 0).unwrap()["starts"], json!({"goals/a": 30_000}));
    }

    #[test]
    fn lanes_are_added_set_and_removed() {
        let mut c = core();
        let add = LaneOp::Add { addr: at(35), name: "Face-off".into(), resume: true };
        let (_, fx) = c.apply(&Command::Lane(add.clone()), 0).unwrap();
        assert_eq!(fx.events[0].body, *json!({"layer": "1-35", "name": "Face-off", "resume": true, "volume": 1.0}).as_object().unwrap());
        assert_eq!(c.apply(&Command::Lane(add), 0).unwrap_err(), 403, "taken");
        let bad = LaneOp::Add { addr: Addr { channel: 9, layer: Some(1) }, name: "X".into(), resume: false };
        assert_eq!(c.apply(&Command::Lane(bad), 0).unwrap_err(), 401);
        let (r, _) = c.apply(&Command::Lane(LaneOp::List(Some(1))), 0).unwrap();
        let Reply::List(lines) = r else { panic!() };
        assert_eq!(lines[3], r#"1-35 Face-off RESUME ON"#);
        assert_eq!(lines[1], r#"1-20 "Break music" RESUME ON"#);
        let set = LaneOp::Set { addr: at(35), name: Some("Big save".into()), resume: Some(false) };
        let (_, fx) = c.apply(&Command::Lane(set.clone()), 0).unwrap();
        assert_eq!(names(&fx), ["LANE"]);
        assert!(c.apply(&Command::Lane(set), 0).unwrap().1.events.is_empty(), "no news");
        let blank = LaneOp::Set { addr: at(35), name: Some("  ".into()), resume: None };
        assert_eq!(c.apply(&Command::Lane(blank), 0).unwrap_err(), 403);
        c.apply(&play("goals/a", 35), 0).unwrap();
        assert_eq!(c.apply(&Command::Lane(LaneOp::Remove(at(35))), 0).unwrap_err(), 403, "not while playing");
        c.apply(&Command::Stop { addr: at(35), mix: None }, 0).unwrap();
        let (_, fx) = c.apply(&Command::Lane(LaneOp::Remove(at(35))), 0).unwrap();
        assert_eq!(fx.events[0].body, *json!({"layer": "1-35", "removed": true}).as_object().unwrap());
        assert_eq!(c.apply(&Command::Lane(LaneOp::Remove(at(35))), 0).unwrap_err(), 401);
    }

    #[test]
    fn a_failed_song_cues_the_next_without_starting_it() {
        let mut c = core();
        c.apply(&Command::Queue { addr: at(60), op: QueueOp::Add { clip: "goals/a".into(), seek: None, at: None } }, 0).unwrap();
        c.apply(&Command::Queue { addr: at(60), op: QueueOp::Add { clip: "goals/b".into(), seek: None, at: None } }, 0).unwrap();
        c.apply(&Command::Play { addr: at(60), clip: None, seek: None, mix: None }, 0).unwrap();
        let fx = c.failed(at(60), 500);
        assert_eq!(names(&fx), ["END", "LOADBG", "QUEUE"]);
        assert_eq!(fx.events[0].body["reason"], "FAILED");
        assert!(c.running(600).is_empty());
    }

    const SA: &str = "spotify:track:4uLU6hMCjMI75M1A2tKUQC";
    const SB: &str = "spotify:track:7ouMYWpwJ422jRcDASZB7P";

    fn spotify_core() -> Core {
        let mut c = core();
        for n in [SA, SB] {
            c.media.insert(n.into(), ClipInfo { length: 200_000, title: None, artist: None });
        }
        c
    }

    #[test]
    fn spotify_after_spotify_is_a_dip() {
        let mut c = spotify_core();
        c.apply(&play(SA, 20), 0).unwrap();
        let (_, fx) = c.apply(&Command::Play { addr: at(60), clip: Some(SB.into()), seek: Some(0), mix: Some(1000) }, 5_000).unwrap();
        assert_eq!(names(&fx), ["SUSPEND", "PLAY"]);
        assert_eq!(fx.events[1].body["mix"], "dip");
        assert_eq!(
            fx.audio,
            [Audio::Pause { lane: at(20), fade: 500 }, Audio::Start { lane: at(60), clip: SB.into(), from: 0, fade_in: 500 }],
            "half the MIX out, without the cover's 800 ms floor, and half in"
        );
        // A local song over Spotify mixes as before.
        let (_, fx) = c.apply(&Command::Play { addr: at(60), clip: Some("goals/a".into()), seek: Some(0), mix: Some(1000) }, 6_000).unwrap();
        assert!(fx.events.iter().all(|e| e.body.get("mix").is_none()));
        assert!(fx.audio.contains(&Audio::Start { lane: at(60), clip: "goals/a".into(), from: 0, fade_in: 1000 }));
    }

    #[test]
    fn a_spotify_song_replacing_one_in_its_lane_dips_too() {
        let mut c = spotify_core();
        c.apply(&play(SA, 60), 0).unwrap();
        let (_, fx) = c.apply(&Command::Play { addr: at(60), clip: Some(SB.into()), seek: Some(0), mix: Some(600) }, 1_000).unwrap();
        assert_eq!(fx.audio[0], Audio::Stop { lane: at(60), fade: 300 });
        assert_eq!(fx.events.iter().find(|e| e.name == "PLAY").unwrap().body["mix"], "dip");
        // Spotify on another channel ends.
        let ch2 = Addr { channel: 2, layer: Some(10) };
        let (_, fx) = c.apply(&Command::Play { addr: ch2, clip: Some(SA.into()), seek: Some(0), mix: None }, 2_000).unwrap();
        assert_eq!(names(&fx), ["END", "QUEUE", "PLAY"]);
        assert_eq!(fx.events[0].body["layer"], "1-60");
    }

    #[test]
    fn one_spotify_cue_is_hot() {
        let mut c = spotify_core();
        let (_, fx) = c.apply(&Command::LoadBg { addr: at(60), clip: SA.into(), seek: Some(24_000), mix: None }, 0).unwrap();
        assert_eq!(fx.audio, [Audio::Cue { lane: at(60), clip: SA.into(), from: 24_000 }]);
        assert_eq!(fx.events[0].body["hot"], true);
        // The operator cues another: it is hot, and the first hears it no longer is.
        let (_, fx) = c.apply(&Command::LoadBg { addr: at(20), clip: SB.into(), seek: Some(0), mix: None }, 0).unwrap();
        assert_eq!(names(&fx), ["LOADBG", "LOADBG"]);
        assert_eq!((fx.events[0].body["layer"].as_str(), fx.events[0].body["hot"].as_bool()), (Some("1-20"), Some(true)));
        assert_eq!((fx.events[1].body["layer"].as_str(), fx.events[1].body["hot"].as_bool()), (Some("1-60"), Some(false)));
        // A cue from the queue does not take the hot cue from another lane.
        c.apply(&Command::LoadBg { addr: at(60), clip: SA.into(), seek: Some(0), mix: None }, 0).unwrap();
        let add = |clip: &str| Command::Queue { addr: at(30), op: QueueOp::Add { clip: clip.into(), seek: Some(0), at: None } };
        c.apply(&add("goals/b"), 0).unwrap();
        c.apply(&add(SB), 0).unwrap();
        c.apply(&Command::Play { addr: at(30), clip: None, seek: Some(0), mix: None }, 0).unwrap();
        let fx = c.tick(90_000);
        let cue = fx.events.iter().find(|e| e.name == "LOADBG").unwrap();
        assert_eq!((cue.body["layer"].as_str(), cue.body["hot"].as_bool()), (Some("1-30"), Some(false)));
        assert!(!fx.audio.iter().any(|a| matches!(a, Audio::Cue { .. })));
    }

    #[test]
    fn a_spotify_failure_ends_the_lanes_playing_it() {
        let mut c = spotify_core();
        c.apply(&play(SA, 60), 0).unwrap();
        assert!(c.spotify_failed(SB, 100).events.is_empty());
        let fx = c.spotify_failed(SA, 100);
        assert_eq!(fx.events[0].body["reason"], "FAILED");
    }
}
