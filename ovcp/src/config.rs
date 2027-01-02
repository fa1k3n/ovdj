//! `default.toml`, the venue: in the spirit of CasparCG's `casparcg.config`, the server's setup describes the
//! venue (channels and their outputs, ports, the media folder, OVR, the Spotify app) and nothing is built in (#47).
//! The game type (lanes and what they hold) is not here: a screen loads it as ordinary OVCP commands.
//!
//! The server reads `$XDG_CONFIG_HOME/ovdj/default.toml` (`~/.config/ovdj/default.toml`) at startup, or the
//! file given with `--config`. Without one, or with no `[[channel]]` in it, it has no channels and no lanes. There is
//! no OVCP command to load a setup: changing it needs a restart. Every key may be left out; command-line options
//! override the file. `default.example.toml` lists them all.

use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::feed::{Genius, Profixio};
use crate::game::{Adapters, OVR, TimeAdapter};
use crate::words::Source;

/// The file's name in the config folder.
pub const FILE: &str = "default.toml";

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub paths: Paths,
    /// `[rcp]` in files from before the protocol's new name (#307).
    #[serde(alias = "rcp")]
    pub ovcp: Ovcp,
    /// The venue's channels, any number. None: the server has no channels and no lanes.
    #[serde(rename = "channel")]
    pub channels: Vec<Channel>,
    /// The operator's headphones (#215). None: the venue has none.
    pub pfl: Option<Pfl>,
    pub sound: SoundSection,
    pub mcp: Mcp,
    pub notice: Notice,
    pub spotify: Spotify,
    pub ovr: Ovr,
    pub profixio: Profixio,
    pub genius: Genius,
    pub gametime: GameTimeSection,
    pub matchdata: MatchDataSection,
}

/// What feeds the game time (#191): one adapter, a table named by its type (`[gametime.ovr]`) with its own settings, as
/// a consumer in CasparCG's channel. No table: no adapter. Only for the first start, before there is a saved state; later
/// ones keep what `MATCH GAMETIME` switched to.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct GameTimeSection {
    pub ovr: Option<SiteFeed>,
    pub profixio: Option<SiteFeed>,
    pub genius: Option<SiteFeed>,
    /// The venue's scoreboard on an input of this computer (#533). Unlike the others its table counts at every start: it
    /// says what is wired. With OVR too, OVR feeds the game time, and the input says whether the clock runs.
    pub gpio: Option<Gpio>,
}

/// `[gametime.gpio]`: where the scoreboard's start and stop is read.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Gpio {
    /// The GPIO's number, not the pin's on the header: 27 is pin 13 of a Raspberry Pi.
    pub pin: u32,
    /// The level while the clock runs.
    pub running: Level,
    /// So long, in ms, a new level has to stay before it counts: a contact bounces.
    pub debounce: u32,
    /// Read from this file instead, which has `1` while the clock runs and else `0`: for the tests, and for other
    /// programs that know the clock.
    pub file: Option<PathBuf>,
}

impl Default for Gpio {
    fn default() -> Self {
        Gpio { pin: 27, running: Level::Low, debounce: 20, file: None }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Low,
    High,
}

/// What feeds the match data: `[matchdata.ovr]` or another site, or nothing. As [`GameTimeSection`].
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MatchDataSection {
    pub ovr: Option<SiteFeed>,
    pub profixio: Option<SiteFeed>,
    pub genius: Option<SiteFeed>,
}

/// A site as an adapter: nothing of its own to set, as what is OVR's is once in `[ovr]`, and so on.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SiteFeed {}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Paths {
    /// The media folder. None: the server runs with a few demo clips.
    pub media: Option<PathBuf>,
    /// Where the server keeps its own files (the media index cache). None: `$XDG_DATA_HOME/ovdj`, or
    /// `~/.local/share/ovdj`.
    pub data: Option<PathBuf>,
    /// The venue's own automation scripts (#335). None: `scripts` beside `default.toml`'s own place.
    pub scripts: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ovcp {
    /// The address TCP and WebSocket listen on; `0.0.0.0` lets other computers in.
    pub address: String,
    pub tcp_port: u16,
    /// OVCP over WebSocket (path `/ovcp`).
    pub ws_port: u16,
    /// Web pages (`http://host:port`) that may open the WebSocket besides the server's own pages and pages on
    /// its machine.
    pub origins: Vec<String>,
    /// Not used any more: it let a kit's own Wi-Fi in without pairing until #589, and the files of those kits still have it.
    pub open_network: Option<toml::Value>,
}

impl Default for Ovcp {
    fn default() -> Self {
        Ovcp { address: "127.0.0.1".into(), tcp_port: 5270, ws_port: 5271, origins: Vec::new(), open_network: None }
    }
}

impl Ovcp {
    /// A port on the address, as a program listens there: an IPv6 address has brackets then (#867).
    pub fn at(&self, port: u16) -> String {
        self.address.parse().map_or_else(|_| format!("{}:{port}", self.address), |ip| std::net::SocketAddr::new(ip, port).to_string())
    }
}

/// `[notice]`: who is told when something goes wrong (#404). Off unless there is a `url`.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Notice {
    /// An ntfy topic, or a webhook. Whoever knows it can read or send there, so it is never in the log.
    pub url: Option<toml::Spanned<String>>,
    /// The arena's name, first in every notice.
    pub arena: Option<String>,
    pub language: Language,
    pub format: NoticeForm,
}

#[cfg(feature = "notice")]
impl Notice {
    /// As the edge that sends them takes it; None: nobody is told.
    pub fn told(&self) -> Option<crate::notice::To> {
        let url = self.url.as_ref()?.get_ref().clone();
        Some(crate::notice::To { url, arena: self.arena.clone(), swedish: self.language == Language::Sv, json: self.format == NoticeForm::Json })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    En,
    Sv,
}

/// `text`: the words alone, as ntfy takes them. `json`: an object with them as `text`, for a webhook.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NoticeForm {
    #[default]
    Text,
    Json,
}

/// `[mcp]`: a server for a language model that helps with setup and planning (#318). Off unless `enabled`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Mcp {
    pub enabled: bool,
    /// Where it listens; from another computer a program needs a paired screen's token.
    pub address: String,
    pub port: u16,
    /// The folder of the game types. None: see [`crate::mcp::folder`].
    pub gametypes: Option<PathBuf>,
}

impl Default for Mcp {
    fn default() -> Self {
        Mcp { enabled: false, address: "127.0.0.1".into(), port: 5272, gametypes: None }
    }
}

/// A channel: its own lanes (layers), master volume and duck. Channels have no priority between them; channels
/// on the same output are mixed, each with its own master volume and duck.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    /// 1 and up: the `ch` of `ch-layer`.
    pub id: toml::Spanned<u32>,
    /// What the screens call it: the heading over its lanes, a group (#264). Left out: `Channel n`.
    #[serde(default)]
    pub name: Option<String>,
    /// One sound output by name: the same as `outputs = [{ name = "…" }]`.
    #[serde(default)]
    pub output: Option<toml::Spanned<String>>,
    /// The sound outputs: the channel's mix goes to every one of them (a muted one gets silence). Numbered from
    /// 1 in this order, as `MIXER ch OUTPUT n` counts them.
    #[serde(default)]
    pub outputs: Option<toml::Spanned<Vec<OutputSetup>>>,
    /// Both sides of a stereo song to one: for a PA that takes one cable.
    #[serde(default)]
    pub mono: bool,
    /// Only to say what it is now: `[pfl]` (#215).
    #[serde(default)]
    headphones: Option<toml::Spanned<toml::Value>>,
}

/// `[sound]`: how the server plays on its outputs.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SoundSection {
    /// How many samples are handed to an output at a time (#279): fewer is quicker from a press to the sound, too few crackle.
    /// None: about 40 ms, as rodio chooses.
    pub buffer: Option<toml::Spanned<u32>>,
}

/// `[pfl]`: the operator's headphones, a bus of their own that the arena does not hear.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pfl {
    /// As a channel's.
    pub outputs: toml::Spanned<Vec<OutputSetup>>,
    /// How much of what the arena hears is mixed in at the first start, 0 to 1; later ones keep what was set.
    #[serde(default)]
    pub blend: Option<toml::Spanned<f64>>,
    /// Where `outputs` is in the file.
    #[serde(skip)]
    pub line: usize,
}

/// One output of a channel, or of the headphones: `{ name = "…" }`, a sound device here, or `{ network = "desks" }`, the desks
/// that listen over the network.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(try_from = "RawOutput")]
pub struct OutputSetup {
    /// `default` (the system's), or a device as `ovdj-engine --list-outputs` shows it: its id (stable over
    /// reboots and re-plugging) or its description.
    pub name: String,
    /// Silence on this output from the start, while it stays open (a standby); `MIXER ch OUTPUT n MUTE OFF`
    /// unmutes it until the next start.
    pub muted: bool,
    /// The desks: `name` is then what people see.
    pub desks: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawOutput {
    name: Option<String>,
    network: Option<String>,
    #[serde(default)]
    muted: bool,
}

impl TryFrom<RawOutput> for OutputSetup {
    type Error = String;
    fn try_from(o: RawOutput) -> Result<OutputSetup, String> {
        match (o.name, o.network.as_deref()) {
            (Some(name), None) => Ok(OutputSetup { name, muted: o.muted, desks: false }),
            (None, Some("desks")) => Ok(OutputSetup { name: OutputSetup::DESKS.into(), muted: o.muted, desks: true }),
            (None, Some(_)) => Err("there is no such network output, only \"desks\"".into()), // not said back, as it may be a secret (#1003)
            _ => Err("an output has either `name` or `network`".into()),
        }
    }
}

impl OutputSetup {
    pub const DESKS: &str = "Desks on the network";
}

impl Channel {
    /// The channel's outputs, whichever way the file gave them.
    pub fn outputs(&self) -> Vec<OutputSetup> {
        match (&self.outputs, &self.output) {
            (Some(o), _) => o.get_ref().clone(),
            (None, Some(name)) => vec![OutputSetup { name: name.get_ref().clone(), muted: false, desks: false }],
            (None, None) => Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Spotify {
    /// Not used yet: the client id of the Spotify app the server plays through.
    pub client_id: Option<String>,
}

/// OVR's own settings, whichever sections it feeds.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ovr {
    /// The district whose games `MATCH GAMES` lists, its number on the site.
    pub district: u32,
    /// The game to follow, its id on the site; else a screen picks one with `MATCH GAME ID`. `--game`
    pub game: Option<String>,
    /// Only for a file from before #191: true is `[gametime.ovr]` and `[matchdata.ovr]`.
    pub follow: bool,
}

impl Default for Ovr {
    fn default() -> Self {
        // 15 is Stockholm.
        Ovr { district: 15, game: None, follow: false }
    }
}

/// The outputs' names: none empty, and each once.
fn named(line: usize, who: &str, outputs: &[OutputSetup]) -> Result<(), String> {
    if outputs.iter().any(|o| o.name.trim().is_empty()) {
        return Err(format!("line {line}: an output's name is empty (\"default\" is the system's)"));
    }
    match outputs.iter().enumerate().find(|(i, o)| outputs[..*i].iter().any(|b| b.name == o.name)) {
        Some((_, o)) => Err(format!("line {line}: {who} the output {:?} twice", o.name)),
        None => Ok(()),
    }
}

/// Where the file has what is looked at after it is read: the settings themselves know nothing of a file.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Places {
    #[serde(alias = "rcp")] // as in Config
    ovcp: PlacesIn,
    ovr: PlacesIn,
    profixio: PlacesIn,
    genius: PlacesIn,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct PlacesIn {
    address: Option<toml::Spanned<toml::Value>>,
    organisation: Option<toml::Spanned<toml::Value>>,
    game: Option<toml::Spanned<String>>,
}

/// Where the file cannot be read and why, as the faults below are said: the line, the key and the reader's words. Never the line itself, nor
/// what is in it, as the reader has them: the address for notices is a secret (#868).
fn unreadable(text: &str, e: &toml::de::Error) -> String {
    let at = e.span().map_or(0, |s| s.start.min(text.len()));
    let (n, from) = (text[..at].matches('\n').count(), text[..at].rfind('\n').map_or(0, |i| i + 1));
    let row = text[from..].lines().next().unwrap_or_default().trim();
    // a key or a table by its plain name only: anything else may be an address in the wrong place, with its https:// or without
    let plain = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
    let at = match row.split_once('=').map(|(k, _)| k.trim()) {
        Some(k) if plain(k) => format!(", key `{k}`"),
        None if row.starts_with('[') && plain(row.trim_matches(['[', ']'])) => format!(", {row}"),
        _ => String::new(),
    };
    let why = e.message().lines().collect::<Vec<_>>().join(", ");
    // the reader's own words without the value that it quotes (#1003); the name in `unknown field` stays, as it shows a typing error
    let why = match ["invalid type", "invalid value", "unknown variant"].iter().find(|w| why.starts_with(**w)) {
        Some(w) => why.rfind(", expected ").map_or_else(|| w.to_string(), |i| format!("{w}{}", &why[i..])),
        None => why,
    };
    format!("line {}{at}: {}", n + 1, if why.contains('/') { "this cannot be here" } else { &why })
}

impl Config {
    /// What feeds the game time and the match data at the first start.
    pub fn adapters(&self) -> Adapters {
        if self.ovr.follow {
            return OVR;
        }
        let gpio = self.gametime.gpio.as_ref().map(|_| TimeAdapter::Gpio);
        let one = |ovr: &Option<SiteFeed>, profixio: &Option<SiteFeed>, genius: &Option<SiteFeed>| {
            [(ovr, Source::Ovr), (profixio, Source::Profixio), (genius, Source::Genius)].into_iter().find(|(f, _)| f.is_some()).map(|(_, s)| s)
        };
        let (t, m) = (&self.gametime, &self.matchdata);
        (one(&t.ovr, &t.profixio, &t.genius).map(TimeAdapter::from).or(gpio), one(&m.ovr, &m.profixio, &m.genius))
    }

    /// The site that a game is followed on at the first start.
    pub fn source(&self) -> Source {
        let (time, data) = self.adapters();
        time.and_then(TimeAdapter::source).or(data).unwrap_or_default()
    }

    /// The game to follow on it, when the file names one.
    pub fn game(&self) -> Option<String> {
        match self.source() {
            Source::Ovr => self.ovr.game.clone(),
            Source::Profixio => self.profixio.game.clone(),
            Source::Genius => self.genius.game.clone(),
        }
    }

    /// One game is followed, on one site: the tables say the same one.
    fn one_site(&self) -> Result<(), String> {
        let (t, m) = (&self.gametime, &self.matchdata);
        let named = [
            (Source::Ovr, t.ovr.is_some() || m.ovr.is_some()),
            (Source::Profixio, t.profixio.is_some() || m.profixio.is_some()),
            (Source::Genius, t.genius.is_some() || m.genius.is_some()),
        ];
        let named: Vec<&str> = named.iter().filter(|(_, is)| *is).map(|(s, _)| s.word()).collect();
        if named.len() > 1 {
            return Err(format!("[gametime] and [matchdata] name more than one site ({}): a game is followed on one", named.join(", ")));
        }
        Ok(())
    }

    /// The file's text to settings; an error names the line and the key.
    pub fn parse(text: &str) -> Result<Config, String> {
        let line = |at: usize| text[..at.min(text.len())].matches('\n').count() + 1;
        let mut c: Config = toml::from_str(text).map_err(|e| unreadable(text, &e))?;
        let places: Places = toml::from_str(text).map_err(|e| unreadable(text, &e))?;
        let at = |v: &Option<toml::Spanned<toml::Value>>| line(v.as_ref().map_or(0, |v| v.span().start));
        if c.ovcp.address.parse::<std::net::IpAddr>().is_err() {
            let good = "127.0.0.1 for this computer only, or 0.0.0.0 to let other devices in";
            return Err(format!("line {}, key `address` under [ovcp]: {good}", at(&places.ovcp.address)));
        }
        if let Some(u) =
            c.notice.url.as_ref().filter(|u| !["https://", "http://"].iter().any(|p| u.get_ref().len() > p.len() && u.get_ref().starts_with(p)))
        {
            return Err(format!("line {}, key `url`: an address that begins with https://", line(u.span().start)));
        }
        // as the client reads it, so that it is not found out when the first notice is sent (#862); the address is a secret
        #[cfg(feature = "notice")]
        if let Some(u) = c.notice.url.as_ref()
            && let Err(why) = reqwest::Url::parse(u.get_ref())
        {
            return Err(format!("line {}, key `url`: it is no address: {why}", line(u.span().start)));
        }
        c.one_site()?;
        let organisation = at(&places.profixio.organisation);
        for g in [places.ovr, places.profixio, places.genius].into_iter().filter_map(|s| s.game) {
            let id = g.get_ref().trim(); // `MATCH GAME` is read word by word
            if !crate::line::is_game(id) && !id.eq_ignore_ascii_case("OFF") {
                return Err(format!("line {}, key `game`: the game's number on the site, such as 1195846", line(g.span().start)));
            }
        }
        let good = |o: &str| (2..=12).contains(&o.len()) && o.bytes().all(|b| b.is_ascii_alphanumeric());
        if !good(&c.profixio.organisation) {
            return Err(format!("line {organisation}, key `organisation` under [profixio]: SHF for handball, SBBF for basketball"));
        }
        let mut seen = std::collections::BTreeSet::new();
        if let Some(h) = c.channels.iter().find_map(|ch| ch.headphones.as_ref()) {
            return Err(format!(
                "line {}, key `headphones`: the headphones are no channel any more: take this channel out, and give its outputs to [pfl], with {{ network = \"desks\" }} among them for the desks",
                line(h.span().start)
            ));
        }
        for ch in &c.channels {
            let id = *ch.id.get_ref();
            if id == 0 {
                return Err(format!("line {}, key `id`: a channel is 1 or more", line(ch.id.span().start)));
            }
            if id == crate::line::PFL {
                return Err(format!("line {}, key `id`: a channel is less than {id}", line(ch.id.span().start)));
            }
            if !seen.insert(id) {
                return Err(format!("line {}, key `id`: channel {id} is there twice", line(ch.id.span().start)));
            }
            match (&ch.output, &ch.outputs) {
                (Some(_), Some(o)) => return Err(format!("line {}, key `outputs`: give `output` or `outputs`, not both", line(o.span().start))),
                (None, None) => return Err(format!("line {}: channel {id} needs `output` or `outputs`", line(ch.id.span().start))),
                (None, Some(o)) if o.get_ref().is_empty() => {
                    return Err(format!("line {}, key `outputs`: channel {id} needs at least one output", line(o.span().start)));
                }
                _ => {}
            }
            let at = ch.outputs.as_ref().map(|o| o.span().start).or_else(|| ch.output.as_ref().map(|o| o.span().start));
            named(line(at.unwrap_or_default()), &format!("channel {id} has"), &ch.outputs())?;
        }
        if let Some(p) = &mut c.pfl {
            p.line = line(p.outputs.span().start);
            let (own, at) = (p.outputs.get_ref(), p.line);
            if own.is_empty() {
                return Err(format!("line {at}, key `outputs`: the headphones need at least one output; without headphones, leave [pfl] out"));
            }
            named(at, "[pfl] has", own)?;
            // on an output of the arena's, the arena would hear what is listened to
            for ch in &c.channels {
                if let Some(o) = ch.outputs().iter().find(|o| own.iter().any(|w| w.name == o.name)) {
                    return Err(format!(
                        "line {at}, key `outputs`: the headphones need an output of their own: {} is channel {}'s too",
                        o.name,
                        ch.id.get_ref()
                    ));
                }
            }
            if let Some(b) = p.blend.as_ref().filter(|b| !(0.0..=1.0).contains(b.get_ref())) {
                return Err(format!("line {}, key `blend`: 0 to 1", line(b.span().start)));
            }
        }
        if let Some(b) = c.sound.buffer.as_ref().filter(|b| !(64..=8192).contains(b.get_ref())) {
            return Err(format!("line {}, key `buffer`: 64 to 8192 samples", line(b.span().start)));
        }
        Ok(c)
    }

    /// Read a file; the error names the file, and the line and the key.
    pub fn load(path: &Path) -> Result<Config, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Config::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The setup the server starts with: `--config FILE` (which must be there), else `default.toml` in the
    /// config folder when there is one. Gives the file read, if any.
    pub fn find(given: Option<&Path>) -> Result<(Config, Option<PathBuf>), String> {
        Config::find_with(given, default_path())
    }

    fn find_with(given: Option<&Path>, default: Option<PathBuf>) -> Result<(Config, Option<PathBuf>), String> {
        let path = match given {
            Some(p) => p.to_path_buf(),
            None => match default.filter(|p| p.exists()) {
                Some(p) => p,
                None => return Ok((Config::default(), None)),
            },
        };
        Config::load(&path).map(|c| (c, Some(path)))
    }

    /// The channel ids, in order.
    pub fn channel_ids(&self) -> Vec<u32> {
        let mut ids: Vec<u32> = self.channels.iter().map(|c| *c.id.get_ref()).collect();
        ids.sort_unstable();
        ids
    }

    /// Every channel's outputs, and those of the headphones ([`crate::line::PFL`]).
    pub fn outputs(&self) -> Vec<(u32, Vec<OutputSetup>)> {
        let arena = self.channels.iter().map(|c| (*c.id.get_ref(), c.outputs()));
        arena.chain(self.pfl.iter().map(|p| (crate::line::PFL, p.outputs.get_ref().clone()))).collect()
    }

    /// The data folder, or its default.
    pub fn data(&self) -> Option<PathBuf> {
        self.paths.data.clone().or_else(|| xdg("XDG_DATA_HOME", ".local/share").map(|d| d.join("ovdj")))
    }
}

/// The folder of the venue's own automation scripts: `$XDG_CONFIG_HOME/ovdj/scripts`, or `~/.config/ovdj/scripts`.
pub fn default_scripts() -> Option<PathBuf> {
    default_path().and_then(|p| Some(p.parent()?.join("scripts")))
}

/// `$XDG_CONFIG_HOME/ovdj/default.toml`, or `~/.config/ovdj/default.toml`.
pub fn default_path() -> Option<PathBuf> {
    xdg("XDG_CONFIG_HOME", ".config").map(|d| d.join("ovdj").join(FILE))
}

/// What the server kept under its old name, RinkDJ (#136, RP-109): its setup file and its data folder go to OV DJ's
/// places once, when OV DJ has none of its own yet. The desk's files in the old folder are left to the desk.
/// What was moved, to be told.
pub fn move_old_name() -> Vec<String> {
    // RinkDJ never ran on Windows.
    if cfg!(windows) {
        return Vec::new();
    }
    move_old_name_in(xdg("XDG_CONFIG_HOME", ".config").as_deref(), xdg("XDG_DATA_HOME", ".local/share").as_deref())
}

pub fn move_old_name_in(config: Option<&Path>, data: Option<&Path>) -> Vec<String> {
    let mut pairs = Vec::new();
    if let Some(c) = config {
        pairs.push((c.join("rinkdj").join(FILE), c.join("ovdj").join(FILE)));
    }
    if let Some(d) = data {
        pairs.push((d.join("rinkdj"), d.join("ovdj")));
    }
    let mut moved = Vec::new();
    for (old, new) in pairs {
        if new.exists() || !old.exists() {
            continue;
        }
        let done = new.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|_| std::fs::rename(&old, &new));
        match done {
            Ok(()) => moved.push(format!("{} to {}", old.display(), new.display())),
            Err(e) => eprintln!("could not move {} to {}: {e}", old.display(), new.display()),
        }
    }
    moved
}

fn xdg(var: &str, under_home: &str) -> Option<PathBuf> {
    let xdg = std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from);
    // Windows has one folder for both: %APPDATA%\ovdj holds default.toml and what the server keeps (#144).
    if cfg!(windows) {
        return xdg.or_else(|| std::env::var_os("APPDATA").map(PathBuf::from));
    }
    xdg.or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(under_home)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: RP-28.
    #[test]
    fn the_example_file_parses() {
        let c = Config::parse(include_str!("../default.example.toml")).unwrap();
        assert_eq!(c.paths, Paths::default(), "it can ship as it is: no media folder that may be missing");
        assert_eq!(c.ovcp.tcp_port, 5270);
        assert_eq!(c.mcp, Mcp::default(), "MCP is off");
        assert_eq!((c.adapters(), &c.ovr), ((None, None), &Ovr::default()));
        assert!(c.ovcp.origins.is_empty());
        assert_eq!(c.channel_ids(), [1, 2]);
        assert!(c.channels.iter().all(|c| c.outputs() == [OutputSetup { name: "default".into(), muted: false, desks: false }] && !c.mono));
    }

    /// Requirements: RP-28.
    #[test]
    fn an_empty_file_is_the_defaults_with_no_channels_and_typos_are_refused() {
        assert_eq!(Config::parse("").unwrap(), Config::default());
        assert!(Config::parse("").unwrap().channel_ids().is_empty());
        assert_eq!(Config::parse("[ovcp]\ntcp_port = 6000\n").unwrap().ovcp.ws_port, 5271);
        let mcp = Config::parse("[mcp]\nenabled = true\n").unwrap().mcp;
        assert_eq!((mcp.enabled, mcp.address.as_str(), mcp.port), (true, "127.0.0.1", 5272));
        assert_eq!(Config::parse("[rcp]\ntcp_port = 6000\n").unwrap().ovcp.tcp_port, 6000, "a file from before OVCP (#307)");
        // a kit from before #589 starts with the file it has
        assert!(Config::parse("[ovcp]\nopen_network = \"10.42.0.1/24\"\n").is_ok());
        let e = Config::parse("[paths]\nmedai = \"/x\"\n").unwrap_err();
        assert!(e.contains("medai") && e.contains("line 2"), "{e}");
    }

    /// Requirements: RP-58.
    #[test]
    fn any_number_of_channels_and_a_bad_one_names_its_line_and_key() {
        let three = "[[channel]]\nid = 3\noutput = \"default\"\n\n[[channel]]\nid = 1\noutput = \"default\"\n";
        assert_eq!(Config::parse(three).unwrap().channel_ids(), [1, 3]);
        let twice = "[[channel]]\nid = 2\noutput = \"default\"\n\n[[channel]]\nid = 2\noutput = \"default\"\n";
        assert_eq!(Config::parse(twice).unwrap_err(), "line 6, key `id`: channel 2 is there twice");
        assert_eq!(Config::parse("[[channel]]\nid = 0\noutput = \"default\"\n").unwrap_err(), "line 2, key `id`: a channel is 1 or more");
        let e = Config::parse("[[channel]]\nid = 1\n").unwrap_err();
        assert!(e.contains("output") && e.contains("line 2"), "{e}");
        let e = Config::parse("[[channel]]\nid = 1\noutput = \"default\"\npriority = 2\n").unwrap_err();
        assert!(e.contains("priority") && e.contains("line 4"), "channels have no priority: {e}");
        let e = Config::parse("[[channel]]\nid = \"one\"\noutput = \"default\"\n").unwrap_err();
        assert!(e.contains("line 2"), "{e}");
    }

    /// Requirements: RP-71, RP-76.
    #[test]
    fn a_channel_has_one_output_or_several_with_mute_and_mono() {
        let one = Config::parse("[[channel]]\nid = 1\noutput = \"Scarlett 2i2 USB\"\n").unwrap();
        assert_eq!(one.channels[0].outputs(), [OutputSetup { name: "Scarlett 2i2 USB".into(), muted: false, desks: false }]);
        let two = "[[channel]]\nid = 1\nmono = true\noutputs = [\n  { name = \"alsa_output.usb-Focusrite\" },\n  { name = \"default\", muted = true },\n]\n";
        let c = Config::parse(two).unwrap();
        assert!(c.channels[0].mono);
        assert_eq!(
            c.channels[0].outputs(),
            [
                OutputSetup { name: "alsa_output.usb-Focusrite".into(), muted: false, desks: false },
                OutputSetup { name: "default".into(), muted: true, desks: false }
            ]
        );
        let both = "[[channel]]\nid = 1\noutput = \"default\"\noutputs = [{ name = \"default\" }]\n";
        assert_eq!(Config::parse(both).unwrap_err(), "line 4, key `outputs`: give `output` or `outputs`, not both");
        let e = Config::parse("[[channel]]\nid = 1\noutputs = []\n").unwrap_err();
        assert!(e.contains("at least one") && e.contains("line 3"), "{e}");
        let e = Config::parse("[[channel]]\nid = 1\noutputs = [{ name = \"default\" }, { name = \"default\", muted = true }]\n").unwrap_err();
        assert!(e.contains("twice") && e.contains("line 3"), "{e}");
        let e = Config::parse("[[channel]]\nid = 1\noutputs = [{ name = \"default\", mute = true }]\n").unwrap_err();
        assert!(e.contains("mute") && e.contains("line 3"), "a typo is refused: {e}");
        let e = Config::parse("[[channel]]\nid = 1\noutput = \"\"\n").unwrap_err();
        assert!(e.contains("empty"), "{e}");
    }

    /// Requirements: RP-125.
    #[test]
    fn the_headphones_are_a_bus_with_outputs_of_their_own() {
        let ch = "[[channel]]\nid = 1\noutputs = [{ name = \"usb\" }, { network = \"desks\", muted = true }]\n";
        let c = Config::parse(ch).unwrap();
        assert!(c.pfl.is_none());
        // the desk is an output like a sound card (#215)
        assert_eq!(c.channels[0].outputs()[1], OutputSetup { name: OutputSetup::DESKS.into(), muted: true, desks: true });
        let pfl = |outputs: &str| format!("[[channel]]\nid = 1\noutput = \"usb\"\n[pfl]\noutputs = [{outputs}]\n");
        let p = Config::parse(&(pfl("{ name = \"jack\" }, { network = \"desks\" }") + "blend = 0.25\n")).unwrap().pfl.unwrap();
        assert_eq!(p.outputs.get_ref().iter().map(|o| o.desks).collect::<Vec<_>>(), [false, true]);
        assert_eq!(*p.blend.unwrap().get_ref(), 0.25);
        let e = |text: &str| Config::parse(text).unwrap_err();
        assert_eq!(
            e(&pfl("{ name = \"jack\" }, { name = \"usb\" }")),
            "line 5, key `outputs`: the headphones need an output of their own: usb is channel 1's too"
        );
        let both = e(&format!("{ch}[pfl]\noutputs = [{{ network = \"desks\" }}]\n"));
        assert_eq!(both, "line 5, key `outputs`: the headphones need an output of their own: Desks on the network is channel 1's too");
        assert_eq!(e(&pfl("")), "line 5, key `outputs`: the headphones need at least one output; without headphones, leave [pfl] out");
        assert_eq!(e(&(pfl("{ name = \"jack\" }") + "blend = 2.0\n")), "line 6, key `blend`: 0 to 1");
        assert_eq!(e(&pfl("{ name = \"jack\" }, { name = \"jack\" }")), "line 5: [pfl] has the output \"jack\" twice");
        assert!(e(&pfl("{ network = \"tablets\" }")).contains("only \"desks\""));
        assert!(e(&pfl("{ name = \"jack\", network = \"desks\" }")).contains("either `name` or `network`"));
        // a file of #90 says what to write now
        let old = e("[[channel]]\nid = 9\noutput = \"jack\"\nheadphones = true\n");
        assert!(old.starts_with("line 4, key `headphones`") && old.contains("[pfl]"), "{old}");
    }

    /// Requirements: RP-58, RP-59.
    #[test]
    fn a_missing_file_is_no_setup_and_a_given_one_must_be_there() {
        let dir = tempfile::tempdir().unwrap();
        let none = dir.path().join("none.toml");
        assert_eq!(Config::find_with(None, Some(none.clone())).unwrap(), (Config::default(), None), "no default.toml: no channels");
        let e = Config::find(Some(&none)).unwrap_err();
        assert!(e.contains("none.toml"), "{e}");
        let bad = dir.path().join("bad.toml");
        std::fs::write(&bad, "[[channel]]\nid = 1\noutput = \"default\"\nprio = 1\n").unwrap();
        let e = Config::find(Some(&bad)).unwrap_err();
        assert!(e.contains("bad.toml") && e.contains("line 4") && e.contains("prio"), "{e}");
        let good = dir.path().join("good.toml");
        std::fs::write(&good, "[[channel]]\nid = 3\noutput = \"default\"\n").unwrap();
        let (c, from) = Config::find(Some(&good)).unwrap();
        assert_eq!((c.channel_ids(), from), (vec![3], Some(good.clone())));
        let (c, from) = Config::find_with(None, Some(good.clone())).unwrap();
        assert_eq!((c.channel_ids(), from), (vec![3], Some(good)), "the default file when there is one");
    }

    /// Requirements: RP-116.
    #[test]
    fn an_adapter_is_a_table_named_by_its_type_under_its_section() {
        let of = |text: &str| Config::parse(text).unwrap().adapters();
        let (time, data) = OVR;
        assert_eq!(of(""), (None, None), "left out: no adapter");
        assert_eq!(of("[gametime]\n[matchdata]\n"), (None, None));
        assert_eq!(of("[matchdata.ovr]\n"), (None, data));
        assert_eq!(of("[gametime.ovr]\n"), (time, None));
        assert_eq!(of("[gametime.ovr]\n[matchdata.ovr]\n[ovr]\ndistrict = 3\n"), OVR);
        assert_eq!((Config::default().ovr.district, Config::parse("[ovr]\ndistrict = 3\n").unwrap().ovr.district), (15, 3));
        // The other sites (#467), one at a time.
        let c = Config::parse("[gametime.profixio]\n[matchdata.profixio]\n[profixio]\nclub = 7\ngame = \"12\"\n").unwrap();
        assert_eq!(
            (c.adapters(), c.source(), c.game()),
            ((Some(TimeAdapter::Profixio), Some(Source::Profixio)), Source::Profixio, Some("12".into()))
        );
        assert_eq!((c.profixio.organisation.as_str(), c.profixio.club, c.profixio.venue), ("SHF", Some(7), None));
        assert_eq!(of("[matchdata.genius]\n"), (None, Some(Source::Genius)));
        assert!(Config::parse("[gametime.ovr]\n[matchdata.genius]\n").unwrap_err().contains("ovr, genius"));
        assert!(Config::parse("[profixio]\norganisation = \"../x\"\n").is_err());
        // The scoreboard's input: with OVR beside it, OVR feeds the game time.
        let gpio = Some(TimeAdapter::Gpio);
        assert_eq!(of("[gametime.gpio]\n"), (gpio, None));
        assert_eq!(of("[gametime.gpio]\npin = 17\n[gametime.ovr]\n"), (time, None));
        let input = |text: &str| Config::parse(text).unwrap().gametime.gpio.unwrap();
        assert_eq!(input("[gametime.gpio]\n"), Gpio { pin: 27, running: Level::Low, debounce: 20, file: None });
        assert_eq!(input("[gametime.gpio]\nrunning = \"high\"\ndebounce = 5\n").running, Level::High);
        // A file from before the two sections still starts, and means the same.
        assert_eq!(of("[ovr]\nfollow = true\n"), OVR);
        assert_eq!(of("[ovr]\nfollow = false\n[matchdata.ovr]\n"), (None, data));
        // By hand is no adapter, the score table is not built yet, and a section has one: each names its line.
        for (bad, line, word) in [
            ("[matchdata.ovr]\n[gametime.hand]\n", "line 2", "hand"),
            ("[gametime.rs232]\nport = \"/dev/ttyUSB0\"\n", "line 1", "rs232"),
            ("[gametime.ovr]\n\n[gametime.rs232]\n", "line 3", "rs232"),
            ("[gametime.ovr]\n\n[gametime.ovr]\n", "line 3", "ovr"),
            ("[gametime]\nadapter = \"ovr\"\n", "line 2", "adapter"),
            ("[gametime.gpio]\nrunning = \"yes\"\n", "line 2", "running"),
            ("[gametime.gpio]\nlevel = 1\n", "line 2", "level"),
            ("[matchdata.ovr]\ndistrict = 15\n", "line 2", "district"),
            ("[ovr]\ndistrict = \"Stockholm\"\n", "line 2", "district"),
        ] {
            let e = Config::parse(bad).unwrap_err();
            assert!(e.contains(line) && e.contains(word), "{bad}: {e}");
        }
    }

    /// Requirements: RP-109.
    #[test]
    fn the_files_of_the_old_name_are_moved_once() {
        let (config, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let (c, d) = (config.path(), data.path());
        std::fs::create_dir_all(c.join("rinkdj")).unwrap();
        std::fs::write(c.join("rinkdj/default.toml"), "venue").unwrap();
        std::fs::write(c.join("rinkdj/desktop.ini"), "the desk's own").unwrap();
        std::fs::create_dir_all(d.join("rinkdj")).unwrap();
        std::fs::write(d.join("rinkdj/media.json"), "index").unwrap();
        let moved = move_old_name_in(Some(c), Some(d));
        assert_eq!(moved.len(), 2, "{moved:?}");
        assert_eq!(std::fs::read_to_string(c.join("ovdj/default.toml")).unwrap(), "venue");
        assert_eq!(std::fs::read_to_string(d.join("ovdj/media.json")).unwrap(), "index");
        assert!(!c.join("rinkdj/default.toml").exists() && !d.join("rinkdj").exists());
        assert!(c.join("rinkdj/desktop.ini").exists(), "the desk's files are the desk's to move");
        // once: OV DJ's own files are never written over
        std::fs::write(c.join("rinkdj/default.toml"), "old again").unwrap();
        assert!(move_old_name_in(Some(c), Some(d)).is_empty());
        assert_eq!(std::fs::read_to_string(c.join("ovdj/default.toml")).unwrap(), "venue");
    }

    /// Requirements: RP-149.
    #[test]
    fn the_sound_buffer_is_set_within_limits() {
        assert_eq!(Config::parse("").unwrap().sound.buffer, None);
        assert_eq!(Config::parse("[sound]\nbuffer = 256\n").unwrap().sound.buffer.map(|b| *b.get_ref()), Some(256));
        for bad in ["32", "8193", "0"] {
            let e = Config::parse(&format!("[sound]\nbuffer = {bad}\n")).unwrap_err();
            assert!(e.contains("line 2, key `buffer`"), "{e}");
        }
        assert!(Config::parse("[sound]\nbufer = 256\n").is_err());
    }
}
