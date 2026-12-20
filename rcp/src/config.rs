//! `rinkdj.toml`, the server's settings, in the spirit of CasparCG's `casparcg.config`. Every key may be left
//! out; command-line options override the file. `rinkdj.example.toml` lists them all.

use std::path::PathBuf;

use serde::Deserialize;

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub paths: Paths,
    pub rcp: Rcp,
    /// Not used yet: where each channel sounds, for the audio engine.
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

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    pub id: u32,
    /// The sound output by name, as the audio engine will list them.
    pub output: String,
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
    /// Follow a game on stats.swehockey.se (needs the `ovr` feature). `--ovr`
    pub follow: bool,
    /// The game to follow, its id on the site; else a screen picks one with `MATCH GAME ID`. `--game`
    pub game: Option<String>,
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        toml::from_str(text).map_err(|e| e.to_string())
    }

    pub fn load(path: &std::path::Path) -> Result<Config, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Config::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The data folder, or its default.
    pub fn data(&self) -> Option<PathBuf> {
        self.paths.data.clone().or_else(|| {
            let xdg = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()).map(PathBuf::from);
            xdg.or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share"))).map(|d| d.join("rinkdj"))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: RP-28.
    #[test]
    fn the_example_file_parses() {
        let c = Config::parse(include_str!("../rinkdj.example.toml")).unwrap();
        assert_eq!(c.paths.media, Some("/srv/rinkdj/media".into()));
        assert_eq!(c.rcp.tcp_port, 5270);
        assert!(c.rcp.origins.is_empty());
        assert_eq!(c.channels.len(), 2);
    }

    /// Requirements: RP-28.
    #[test]
    fn an_empty_file_is_the_defaults_and_typos_are_refused() {
        assert_eq!(Config::parse("").unwrap(), Config::default());
        assert_eq!(Config::parse("[rcp]\ntcp_port = 6000\n").unwrap().rcp.ws_port, 5271);
        let e = Config::parse("[paths]\nmedai = \"/x\"\n").unwrap_err();
        assert!(e.contains("medai"), "{e}");
    }
}
