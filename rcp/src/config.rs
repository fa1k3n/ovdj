//! `default.toml`, the venue: in the spirit of CasparCG's `casparcg.config`, the server's setup describes the
//! venue (channels and their outputs, ports, the media folder, OVR, the Spotify app) and nothing is built in (#47).
//! The game type (lanes and what they hold) is not here: a screen loads it as ordinary RCP commands.
//!
//! The server reads `$XDG_CONFIG_HOME/rinkdj/default.toml` (`~/.config/rinkdj/default.toml`) at startup, or the
//! file given with `--config`. Without one, or with no `[[channel]]` in it, it has no channels and no lanes. There is
//! no RCP command to load a setup: changing it needs a restart. Every key may be left out; command-line options
//! override the file. `default.example.toml` lists them all.

use std::path::{Path, PathBuf};

use serde::Deserialize;

/// The file's name in the config folder.
pub const FILE: &str = "default.toml";

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub paths: Paths,
    pub rcp: Rcp,
    /// The venue's channels, any number. None: the server has no channels and no lanes.
    #[serde(rename = "channel")]
    pub channels: Vec<Channel>,
    pub spotify: Spotify,
    pub ovr: Ovr,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Paths {
    /// The media folder. None: the server runs with a few demo clips.
    pub media: Option<PathBuf>,
    /// Where the server keeps its own files (the media index cache). None: `$XDG_DATA_HOME/rinkdj`, or
    /// `~/.local/share/rinkdj`.
    pub data: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rcp {
    /// The address TCP and WebSocket listen on; `0.0.0.0` lets other computers in.
    pub address: String,
    pub tcp_port: u16,
    /// RCP over WebSocket (path `/rcp`).
    pub ws_port: u16,
    /// Web pages (`http://host:port`) that may open the WebSocket besides the server's own pages and pages on
    /// its machine.
    pub origins: Vec<String>,
}

impl Default for Rcp {
    fn default() -> Self {
        Rcp { address: "127.0.0.1".into(), tcp_port: 5270, ws_port: 5271, origins: Vec::new() }
    }
}

/// A channel: its own lanes (layers), master volume and duck. Channels have no priority between them; channels
/// on the same output are mixed, each with its own master volume and duck.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    /// 1 and up: the `ch` of `ch-layer`.
    pub id: toml::Spanned<u32>,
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
}

/// One output of a channel.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OutputSetup {
    /// `default` (the system's), or a device as `rinkdj-rcp --list-outputs` shows it: its id (stable over
    /// reboots and re-plugging) or its description.
    pub name: String,
    /// Silence on this output from the start, while it stays open (a standby); `MIXER ch OUTPUT n MUTE OFF`
    /// unmutes it until the next start.
    #[serde(default)]
    pub muted: bool,
}

impl Channel {
    /// The channel's outputs, whichever way the file gave them.
    pub fn outputs(&self) -> Vec<OutputSetup> {
        match (&self.outputs, &self.output) {
            (Some(o), _) => o.get_ref().clone(),
            (None, Some(name)) => vec![OutputSetup { name: name.get_ref().clone(), muted: false }],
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

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ovr {
    /// The OVR connection on at the first start, before there is a saved state (needs the `ovr` feature); later
    /// starts keep what `MATCH OVR ON|OFF` set. `--ovr`
    pub follow: bool,
    /// The game to follow, its id on the site; else a screen picks one with `MATCH GAME ID`. `--game`
    pub game: Option<String>,
}

impl Config {
    /// The file's text to settings; an error names the line and the key.
    pub fn parse(text: &str) -> Result<Config, String> {
        let c: Config = toml::from_str(text).map_err(|e| e.to_string().trim_end().to_string())?;
        let line = |at: usize| text[..at.min(text.len())].matches('\n').count() + 1;
        let mut seen = std::collections::BTreeSet::new();
        for ch in &c.channels {
            let id = *ch.id.get_ref();
            if id == 0 {
                return Err(format!("line {}, key `id`: a channel is 1 or more", line(ch.id.span().start)));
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
            let names = ch.outputs.as_ref().map(|o| (o.span().start, o.get_ref().iter().map(|o| o.name.as_str()).collect::<Vec<_>>()));
            let names = names.or_else(|| ch.output.as_ref().map(|o| (o.span().start, vec![o.get_ref().as_str()])));
            if let Some((at, names)) = names {
                if names.iter().any(|n| n.trim().is_empty()) {
                    return Err(format!("line {}: an output's name is empty (\"default\" is the system's)", line(at)));
                }
                if let Some(n) = names.iter().enumerate().find_map(|(i, n)| names[..i].contains(n).then_some(n)) {
                    return Err(format!("line {}: channel {id} has the output {n:?} twice", line(at)));
                }
            }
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

    /// The data folder, or its default.
    pub fn data(&self) -> Option<PathBuf> {
        self.paths.data.clone().or_else(|| xdg("XDG_DATA_HOME", ".local/share").map(|d| d.join("rinkdj")))
    }
}

/// `$XDG_CONFIG_HOME/rinkdj/default.toml`, or `~/.config/rinkdj/default.toml`.
pub fn default_path() -> Option<PathBuf> {
    xdg("XDG_CONFIG_HOME", ".config").map(|d| d.join("rinkdj").join(FILE))
}

fn xdg(var: &str, under_home: &str) -> Option<PathBuf> {
    let xdg = std::env::var_os(var).filter(|v| !v.is_empty()).map(PathBuf::from);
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
        assert_eq!(c.rcp.tcp_port, 5270);
        assert!(c.rcp.origins.is_empty());
        assert_eq!(c.channel_ids(), [1, 2]);
        assert!(c.channels.iter().all(|c| c.outputs() == [OutputSetup { name: "default".into(), muted: false }] && !c.mono));
    }

    /// Requirements: RP-28.
    #[test]
    fn an_empty_file_is_the_defaults_with_no_channels_and_typos_are_refused() {
        assert_eq!(Config::parse("").unwrap(), Config::default());
        assert!(Config::parse("").unwrap().channel_ids().is_empty());
        assert_eq!(Config::parse("[rcp]\ntcp_port = 6000\n").unwrap().rcp.ws_port, 5271);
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
        assert_eq!(one.channels[0].outputs(), [OutputSetup { name: "Scarlett 2i2 USB".into(), muted: false }]);
        let two = "[[channel]]\nid = 1\nmono = true\noutputs = [\n  { name = \"alsa_output.usb-Focusrite\" },\n  { name = \"default\", muted = true },\n]\n";
        let c = Config::parse(two).unwrap();
        assert!(c.channels[0].mono);
        assert_eq!(
            c.channels[0].outputs(),
            [OutputSetup { name: "alsa_output.usb-Focusrite".into(), muted: false }, OutputSetup { name: "default".into(), muted: true }]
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
}
