//! The words that all layers share (#460): what is known of a song, the shapes and limits of a value, a game's format, and the
//! checks of a name, a colour or an icon. Plain data and sums: nothing here knows a rule, a lane or the time.

use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::grid::Grid;

/// What the media index knows of a clip.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipInfo {
    pub length: u64,
    pub title: Option<String>,
    pub artist: Option<String>,
    /// The cover's address (a streaming track's album art, #82); None when there is none.
    pub art: Option<String>,
    /// The kind of music, as the file's tag has it (#134).
    pub style: Option<String>,
    /// Beats a minute: the tag's, else measured ([`crate::tempo`]). None when neither gives one.
    pub tempo: Option<u32>,
    /// Where its beats are, once measured (#220); None also when it has none.
    pub beats: Option<Arc<Grid>>,
    /// The recording's code (ISRC), as the file's tag has it (#176).
    pub isrc: Option<String>,
    /// Who wrote it, as the file's tag has it (#232): a report to STIM asks for it.
    pub composer: Option<String>,
    /// Who released the recording, from the tag: a report to SAMI and IFPI is about recordings (#232).
    pub label: Option<String>,
    /// The file's own mark, from its content: the same under another name. None for a streaming track.
    pub mark: Option<String>,
    /// When it was first seen, seconds since 1970; 0 when that is not known.
    pub added: u64,
}

impl ClipInfo {
    /// The clip as `CINF`, `MEDIA LIST` and `STREAMING TRACKS` give it: what is not known is left out.
    pub fn json(&self, clip: &str) -> Value {
        let name = clip.rsplit(['/', ':']).next().unwrap_or(clip);
        let mut v = track_json(clip, Some(self.title.as_deref().unwrap_or(name)), self.artist.as_deref(), self.length, self.art.as_deref());
        if let Some(s) = &self.style {
            v["style"] = s.as_str().into();
        }
        if let Some(t) = self.tempo {
            v["tempo"] = t.into();
        }
        if let Some(i) = &self.isrc {
            v["isrc"] = i.as_str().into();
        }
        if let Some(c) = &self.composer {
            v["composer"] = c.as_str().into();
        }
        if let Some(l) = &self.label {
            v["label"] = l.as_str().into();
        }
        if self.added > 0 {
            v["added"] = self.added.into();
        }
        v
    }
}

/// A track as `CINF`, `STREAMING LINK` and `STREAMING TRACKS` give it: `art` left out when there is none (#82).
pub fn track_json(clip: &str, title: Option<&str>, artist: Option<&str>, length: u64, art: Option<&str>) -> Value {
    let mut v = json!({"clip": clip, "title": title, "artist": artist, "length": length});
    if let Some(a) = art {
        v["art"] = a.into();
    }
    v
}

/// Where a portable kit has the songs of the USB stick in its socket (#616), in the music folder: a folder for each stick in it. They are
/// there only while the stick is.
pub const STICKS: &str = "USB/";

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

pub fn is_spotify(clip: &str) -> bool {
    clip.starts_with("spotify:")
}

/// Is it heard through Spotify's player here: a Spotify track, or a venue's song ([`crate::venues`])? One at a time then.
pub fn streams(clip: &str) -> bool {
    is_spotify(clip) || mark_of(clip).is_some()
}

/// What a venue's song is called here, before its file's mark.
pub const PREFIX: &str = "venue:";

/// The mark in a venue's song's name.
pub fn mark_of(clip: &str) -> Option<&str> {
    clip.strip_prefix(PREFIX)
}

/// The points between which a song's level moves (#133): where in the song, ms, and dB on top of its `GAIN`; in order.
pub type Anchors = Vec<(u64, f64)>;

/// At most this many a song, this far up or down.
pub const ANCHORS: usize = 32;

pub const ANCHOR_DB: f64 = 30.0;

/// Points as they are kept: in order, to a tenth of a dB; None when they are none, too many, out of range, or two at one place.
pub fn anchors(mut all: Anchors) -> Option<Anchors> {
    all.sort_by_key(|(ms, _)| *ms);
    all.iter_mut().for_each(|(_, db)| *db = (*db * 10.0).round() / 10.0 + 0.0);
    let good = (1..=ANCHORS).contains(&all.len()) && all.iter().all(|(_, db)| db.abs() <= ANCHOR_DB) && all.windows(2).all(|w| w[0].0 < w[1].0);
    good.then_some(all)
}

/// The dB at `ms`: a straight line between two points, and as the first before it and the last after it.
pub fn anchored(all: &[(u64, f64)], ms: u64) -> f64 {
    let after = all.partition_point(|(at, _)| *at <= ms);
    match (after.checked_sub(1).map(|i| all[i]), all.get(after)) {
        (Some((a, x)), Some((b, y))) => x + (y - x) * (ms - a) as f64 / (b - a) as f64,
        (Some((_, x)), None) => x,
        (None, Some((_, y))) => *y,
        (None, None) => 0.0,
    }
}

/// The shape of a fade (#91): what its level, which moves evenly from 0 to 1, is as a gain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    /// Equal power, a quarter of a sine: two songs crossfading are as loud halfway as before and after.
    #[default]
    Smooth,
    /// The gain is the level: a crossfade dips by 3 dB in the middle.
    Linear,
    /// The next song is at full level at once, while the last one fades out (smoothly).
    Cut,
}

impl Shape {
    pub fn parse(w: &str) -> Option<Shape> {
        match w.to_ascii_uppercase().as_str() {
            "SMOOTH" => Some(Shape::Smooth),
            "LINEAR" => Some(Shape::Linear),
            "CUT" => Some(Shape::Cut),
            _ => None,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Shape::Smooth => "SMOOTH",
            Shape::Linear => "LINEAR",
            Shape::Cut => "CUT",
        }
    }
    pub fn gain(self, level: f64) -> f64 {
        let l = level.clamp(0.0, 1.0);
        if self == Shape::Linear { l } else { (l * std::f64::consts::FRAC_PI_2).sin() }
    }
    /// The level that has this gain.
    pub fn level(self, gain: f64) -> f64 {
        let g = gain.clamp(0.0, 1.0);
        if self == Shape::Linear { g } else { g.asin() / std::f64::consts::FRAC_PI_2 }
    }
}

/// How a channel's levels (lane volume, duck, master volume and fades, 0 to 2) map to gain. Each level is
/// mapped on its own and the gains multiply; a fade moves its level evenly and maps every step.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Curve {
    /// The gain is the level.
    Linear,
    /// The gain is the level squared: 0.5 is a quarter (-12 dB), 2.0 is 4× (+12 dB).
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
    /// The level that has this gain.
    pub(crate) fn level(self, gain: f64) -> f64 {
        match self {
            Curve::Linear => gain,
            Curve::Log if gain <= 0.0 => 0.0,
            Curve::Log if gain <= 1.0 => (1.0 + gain.log10() * 20.0 / 60.0).max(0.0),
            Curve::Square | Curve::Log => gain.max(0.0).sqrt(),
        }
    }
}

/// What a channel sounds like now (`SPECTRUM`): the level of each band; its short-term loudness in LUFS and its peak
/// in dBFS (#109), None when nothing measured sounds (silence, or Spotify alone).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Hearing {
    pub bands: Vec<u8>,
    pub lufs: Option<f32>,
    pub peak: Option<f32>,
}

pub(crate) const MAX_MIX: u64 = 60_000;

/// The built-in icons every screen draws (the web screen's pictograms).
pub const ICONS: &[&str] = &[
    "music", "crowd", "mic", "puck", "net", "pause", "whistle", "bolt", "burst", "horn", "drum", "bell", "loop", "trophy", "swap", "flag", "star",
    "clock",
];

/// The form of a sport's name. Which there are is the screens' matter: one that a screen does not know has a plain background.
pub fn is_sport(s: &str) -> bool {
    (1..=20).contains(&s.len()) && s.chars().all(|c| c.is_ascii_lowercase() || c == '-')
}

/// What a game page shows of the match (#920): all of it, if nothing else is said.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Shown {
    /// The teams, the score and the events.
    pub score: bool,
    /// The period and the game clock.
    pub clock: bool,
}

impl Default for Shown {
    fn default() -> Shown {
        Shown { score: true, clock: true }
    }
}

impl Shown {
    pub fn all(&self) -> bool {
        *self == Shown::default()
    }
}

/// A colour: `#rrggbb`, kept in lower case.
pub fn color(s: &str) -> Option<String> {
    let h = s.trim().strip_prefix('#')?;
    (h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit())).then(|| format!("#{}", h.to_ascii_lowercase()))
}

/// An icon: a built-in name, or SVG path data for a 24×24 box (`M4 4h16v16H4z`). Path data can hold nothing but
/// path commands, numbers and spaces, so it can never be markup or script.
pub fn icon(s: &str) -> Option<String> {
    let t = s.trim();
    if ICONS.contains(&t) {
        return Some(t.to_string());
    }
    let path = (2..=2000).contains(&t.len()) && t.starts_with(['M', 'm']) && t.chars().all(|c| "MmLlHhVvCcSsQqTtAaZz0123456789.,+-eE ".contains(c));
    path.then(|| t.to_string())
}

pub fn good_name(n: &str) -> bool {
    (1..=60).contains(&n.chars().count()) && !n.trim().is_empty() && !n.chars().any(char::is_control)
}

/// A site that a game can be followed on (#467).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// stats.swehockey.se: ice hockey.
    #[default]
    Ovr,
    /// Handball, and the lower leagues of basketball.
    Profixio,
    /// Genius Sports: Basketligan.
    Genius,
}

impl Source {
    pub const ALL: [Source; 3] = [Source::Ovr, Source::Profixio, Source::Genius];

    /// As the commands and the settings name it.
    pub fn word(self) -> &'static str {
        match self {
            Source::Ovr => "ovr",
            Source::Profixio => "profixio",
            Source::Genius => "genius",
        }
    }

    /// As people know it.
    pub fn title(self) -> &'static str {
        match self {
            Source::Ovr => "OVR",
            Source::Profixio => "Profixio",
            Source::Genius => "Genius Sports",
        }
    }

    pub fn of(word: &str) -> Option<Source> {
        Source::ALL.into_iter().find(|s| s.word().eq_ignore_ascii_case(word))
    }
}

/// What feeds the game time. A score table over RS-232 comes later. By hand is no adapter: `MATCH SET` always works.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TimeAdapter {
    /// The game followed on OVR. 10 to 25 s late: to show, not to start music from.
    Ovr,
    /// As OVR, from the other sites (#467).
    Profixio,
    Genius,
    /// The venue's scoreboard on an input of this computer (#533): it says when the clock runs, and the engine counts.
    Gpio,
}

impl TimeAdapter {
    /// The site, when it is one.
    pub fn source(self) -> Option<Source> {
        match self {
            TimeAdapter::Ovr => Some(Source::Ovr),
            TimeAdapter::Profixio => Some(Source::Profixio),
            TimeAdapter::Genius => Some(Source::Genius),
            TimeAdapter::Gpio => None,
        }
    }
}

impl From<Source> for TimeAdapter {
    fn from(s: Source) -> TimeAdapter {
        match s {
            Source::Ovr => TimeAdapter::Ovr,
            Source::Profixio => TimeAdapter::Profixio,
            Source::Genius => TimeAdapter::Genius,
        }
    }
}

/// What feeds the match data: a site, always.
pub type DataAdapter = Source;

/// The adapters of the two sections. None: nothing feeds it; the game time is then only what `MATCH SET` says.
pub type Adapters = (Option<TimeAdapter>, Option<DataAdapter>);

/// OVR feeds both.
pub const OVR: Adapters = (Some(TimeAdapter::Ovr), Some(DataAdapter::Ovr));

/// The overtime of a [`Format`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Overtime {
    None,
    /// There is one; how long it is, nobody has said.
    #[default]
    Open,
    Length(u32),
}

/// How a game is played (#289): it differs by league. Chosen per game, kept in the session as the teams are.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(into = "Value", try_from = "Value")]
pub struct Format {
    pub name: String,
    /// 1 to 4.
    pub periods: u32,
    /// A period's length and an intermission's, seconds.
    pub length: u32,
    pub intermission: u32,
    /// The first intermission, when it is another than those after it (3×15: the ice is resurfaced in the second only).
    pub first_intermission: Option<u32>,
    /// Nothing stops the clock (pool play). It is said to the DJ, and does not start or stop anything.
    pub running_clock: bool,
    pub overtime: Overtime,
    pub shootout: bool,
}

impl Default for Format {
    fn default() -> Self {
        Format {
            name: "3×20".into(),
            periods: 3,
            length: 1200,
            intermission: 900,
            first_intermission: None,
            running_clock: false,
            overtime: Overtime::Open,
            shootout: true,
        }
    }
}

impl From<Format> for Value {
    fn from(f: Format) -> Value {
        let overtime = match f.overtime {
            Overtime::None => "none".into(),
            Overtime::Open => "open".into(),
            Overtime::Length(s) => mmss(s),
        };
        let mut v = json!({"name": f.name, "periods": f.periods, "length": mmss(f.length), "intermission": mmss(f.intermission), "overtime": overtime, "shootout": f.shootout});
        if let Some(first) = f.first_intermission {
            v["first_intermission"] = mmss(first).into();
        }
        if f.running_clock {
            v["running_clock"] = true.into();
        }
        v
    }
}

impl TryFrom<Value> for Format {
    type Error = String;
    fn try_from(v: Value) -> Result<Format, String> {
        let time = |k: &str| v[k].as_str().map(secs).ok_or(format!("a game format without {k}"));
        let f = Format {
            name: v["name"].as_str().unwrap_or_default().into(),
            periods: v["periods"].as_u64().unwrap_or(0) as u32,
            length: time("length")?,
            intermission: time("intermission")?,
            first_intermission: v["first_intermission"].as_str().map(secs),
            running_clock: v["running_clock"].as_bool().unwrap_or(false),
            overtime: match v["overtime"].as_str() {
                Some("none") => Overtime::None,
                Some("open") | None => Overtime::Open,
                Some(t) => Overtime::Length(secs(t)),
            },
            shootout: v["shootout"].as_bool().unwrap_or(false),
        };
        // one that was saved when Engine's own were named by age (#620)
        let old = Format::by_old_name(&f.name).filter(|(_, was)| *was == f);
        if f.good() { Ok(old.map_or(f, |(now, _)| now)) } else { Err(format!("not a game format: {v}")) }
    }
}

impl Format {
    /// Those every server has, named by their shape (#620), as the Swedish rules of 2026/27 have them: rule 77 (U13 to U15) and
    /// part 14 (small ice) of the rulebook, and the series rules of the regions and districts. No rule gives a break for
    /// 3×8 and 2×12: they have that of 2×8.
    pub fn built_in() -> [Format; 9] {
        let full = |name: &str, periods, length, intermission| Format { name: name.into(), periods, length, intermission, ..Format::default() };
        // pool play: nothing stops the clock, and a game ends when it is over
        let pool = |name: &str, periods, length, intermission| Format {
            running_clock: true,
            overtime: Overtime::None,
            shootout: false,
            ..full(name, periods, length, intermission)
        };
        [
            Format::default(),
            Format { first_intermission: Some(240), ..full("3×15", 3, 900, 900) },
            full("2×20", 2, 1200, 240),
            full("2×15", 2, 900, 300),
            pool("3×8", 3, 480, 120),
            pool("2×12", 2, 720, 120),
            pool("2×8", 2, 480, 120),
            pool("1×16", 1, 960, 0),
            pool("1×15", 1, 900, 0),
        ]
    }

    /// The format that was called `name` before #620: as it is now, and as it was.
    pub(crate) fn by_old_name(name: &str) -> Option<(Format, Format)> {
        let [seniors, youth, f14, ..] = Format::built_in();
        let (old, now) =
            [("Seniors", seniors), ("F14", f14), ("Youth", youth)].into_iter().find(|(old, _)| old.to_lowercase() == name.trim().to_lowercase())?;
        let was = Format { name: old.into(), intermission: 900, first_intermission: None, ..now.clone() };
        Some((now, was))
    }

    /// A name of 1 to 30 characters, 1 to 4 periods (basketball has four, #455), and times that a game can have.
    pub fn good(&self) -> bool {
        (1..=30).contains(&self.name.chars().count())
            && self.name.trim() == self.name
            && !self.name.chars().any(char::is_control)
            && (1..=4).contains(&self.periods)
            && (60..=3600).contains(&self.length)
            && self.intermission <= 3600
            && self.first_intermission.is_none_or(|s| s <= 3600)
            && !matches!(self.overtime, Overtime::Length(s) if !(60..=3600).contains(&s))
    }

    pub(crate) fn is(&self, name: &str) -> bool {
        // "3x20" and "3 × 20" are the same name: not every keyboard has a ×
        let plain = |s: &str| {
            let s = s.trim().to_lowercase();
            let shape = s.split_once(['x', '×']).map(|(a, b)| (a.trim().parse::<u32>(), b.trim().parse::<u32>()));
            if let Some((Ok(a), Ok(b))) = shape { format!("{a}×{b}") } else { s }
        };
        plain(&self.name) == plain(name)
    }

    /// The seconds played before `period`.
    pub(crate) fn before(&self, period: u32) -> u32 {
        period.saturating_sub(1).min(self.periods) * self.length
    }

    /// A site's period, which has `regular` before overtime: its overtime comes after the format's last, whichever that is.
    pub(crate) fn site_period(&self, p: u32, regular: u32) -> u32 {
        if p > regular { self.periods + (p - regular) } else { p }
    }

    /// What screens show as the period: 1 to the format's last, then `OT` (0 before the game).
    pub(crate) fn label(&self, p: u32) -> Value {
        if p > self.periods { "OT".into() } else { p.into() }
    }

    /// The site shows the time within the period over the score; the events run over the whole game. A clock that is
    /// before the period's start is within the period, and the periods before it are added.
    pub(crate) fn total_clock(&self, period: u32, clock: &str) -> String {
        let (start, s) = (self.before(period), secs(clock));
        if s < start { mmss(start + s) } else { clock.to_string() }
    }
}

/// Seconds of `mm:ss`.
pub(crate) fn secs(clock: &str) -> u32 {
    clock.split_once(':').map_or(0, |(m, s)| m.parse::<u32>().unwrap_or(0) * 60 + s.parse::<u32>().unwrap_or(0))
}

pub(crate) fn mmss(secs: u32) -> String {
    format!("{:02}:{:02}", secs / 60, secs % 60)
}

/// How an export is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Csv,
    Json,
    Text,
}

/// `PLAYLOG EXPORT`: which plays, and how.
#[derive(Clone, Debug, PartialEq)]
pub struct Wanted {
    /// A game's number, as `PLAYLOG GAMES` gives it.
    pub game: Option<u64>,
    /// Days, `2026-12-23`, both included.
    pub from: Option<String>,
    pub to: Option<String>,
    pub form: Form,
    /// The report to a sponsor (#403): of this one, or of each (`*`).
    pub sponsor: Option<String>,
    /// The sponsor report in English; else in Swedish.
    pub english: bool,
}

/// `PLAYLOG …`.
#[derive(Clone, Debug, PartialEq)]
pub enum PlayLogOp {
    Status,
    Games,
    Export(Wanted),
    /// The sponsors with a play then, and how much.
    Sponsors(Wanted),
    Verify(Option<String>),
}

/// What the computer says of itself, once a step ([`crate::health`]). None: it cannot say, or not now.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vitals {
    /// Its processor, °C: the highest since the last time.
    pub temp: Option<f32>,
    /// From where that is hot, and from where it slows down.
    pub limits: Option<[f32; 2]>,
    /// Turns a minute.
    pub fan: Option<f32>,
    /// Its power was too weak at some time since the last time.
    pub weak: Option<bool>,
    /// Percent of the whole computer: all of it, this program, Spotify's player, the sound server.
    pub cpu: Option<f32>,
    pub cpu_engine: Option<f32>,
    pub cpu_spotify: Option<f32>,
    pub cpu_sound: Option<f32>,
    /// Percent in use, and how much there is.
    pub memory: Option<f32>,
    pub memory_mb: Option<u64>,
    /// Free and all, where the state is kept.
    pub disk_mb: Option<(u64, u64)>,
    /// That disk does not answer.
    pub disk_silent: bool,
    /// Nothing at all has come from it in time: nothing else is known.
    pub silent: bool,
    /// Its own to the Wi-Fi that it has joined, dBm.
    pub signal: Option<f32>,
    /// The connections, by their number.
    pub reached: Vec<(u64, Reached)>,
}

/// How a device reaches the computer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reached {
    /// `wifi`: the computer's own; `cable`: its network cable. None: by a network of somebody else's.
    pub by: Option<&'static str>,
    /// dBm, on the computer's own Wi-Fi.
    pub signal: Option<f32>,
    /// To the device and back, ms.
    pub delay: Option<f32>,
}

/// What is kept of the engine's password: a slow, salted hash (PBKDF2, SHA-256), in hex.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Hashed {
    pub rounds: u32,
    pub salt: String,
    pub hash: String,
}

/// As OWASP has it for PBKDF2 with SHA-256; it takes a Raspberry Pi 4 about a second.
pub const ROUNDS: u32 = 600_000;

impl Hashed {
    /// What the password of a user that there is not is compared with: it takes as long, and nothing is it.
    pub fn nobodys() -> Hashed {
        Hashed { rounds: ROUNDS, salt: "00".repeat(16), hash: "00".repeat(32) }
    }
}

impl std::fmt::Debug for Hashed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Hashed")
    }
}
