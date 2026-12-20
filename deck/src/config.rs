//! rinkdj-deck's settings (SD-07): the skin, the brightness and how low Announce takes the music. Kept in its own
//! file, `$XDG_CONFIG_HOME/rinkdj/deck.json` (`~/.config/rinkdj/deck.json`), which the desktop app's Settings
//! write too; the helper reads it again when it changes.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::SKINS;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Config {
    pub skin: String,
    /// 0–100.
    pub brightness: u8,
    /// Announce lowers every channel to this many per cent (the web screen's default too).
    pub announce: u8,
}

impl Default for Config {
    fn default() -> Config {
        Config { skin: "lcars".into(), brightness: 70, announce: 20 }
    }
}

impl Config {
    /// Out-of-range values brought back in.
    fn checked(mut self) -> Config {
        if !SKINS.contains(&self.skin.as_str()) {
            self.skin = Config::default().skin;
        }
        self.brightness = self.brightness.min(100);
        self.announce = self.announce.min(100);
        self
    }

    /// The settings in `file`; the defaults when it is missing or cannot be read.
    pub fn load(file: &Path) -> Config {
        match std::fs::read_to_string(file) {
            Ok(s) => serde_json::from_str::<Config>(&s)
                .map_err(|e| tracing::warn!("{}: {e}; using the defaults", file.display()))
                .unwrap_or_default()
                .checked(),
            Err(_) => Config::default(),
        }
    }
}

/// `$XDG_CONFIG_HOME/rinkdj/deck.json`, else `~/.config/rinkdj/deck.json`.
pub fn default_file() -> PathBuf {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("rinkdj").join("deck.json")
}

/// The settings file, read again when it changes.
pub struct Watched {
    file: PathBuf,
    stamp: Option<SystemTime>,
    pub config: Config,
}

impl Watched {
    pub fn new(file: PathBuf) -> Watched {
        let stamp = Self::stamp(&file);
        let config = Config::load(&file);
        Watched { file, stamp, config }
    }

    fn stamp(file: &Path) -> Option<SystemTime> {
        std::fs::metadata(file).and_then(|m| m.modified()).ok()
    }

    /// Reads the file again when it changed; true when the settings did.
    pub fn poll(&mut self) -> bool {
        let stamp = Self::stamp(&self.file);
        if stamp == self.stamp {
            return false;
        }
        self.stamp = stamp;
        let c = Config::load(&self.file);
        if c == self.config {
            return false;
        }
        tracing::info!("settings from {}: skin {}, brightness {}, announce {}%", self.file.display(), c.skin, c.brightness, c.announce);
        self.config = c;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SD-07: the skin and brightness are kept in the deck's own file, and read again when it changes.
    #[test]
    fn settings_file() {
        let dir = std::env::temp_dir().join(format!("rinkdj-deck-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("deck.json");
        let _ = std::fs::remove_file(&file);
        let mut w = Watched::new(file.clone());
        assert_eq!(w.config, Config::default());
        assert!(!w.poll());
        std::fs::write(&file, r#"{"skin":"solarized-dark","brightness":150}"#).unwrap();
        assert!(w.poll());
        assert_eq!(w.config, Config { skin: "solarized-dark".into(), brightness: 100, announce: 20 });
        std::fs::write(&file, r#"{"skin":"nope","brightness":40,"announce":35}"#).unwrap();
        // the file's time may not have moved within the same instant on every file system: look again
        let mut w2 = Watched::new(file.clone());
        assert!(!w2.poll());
        assert_eq!(w2.config, Config { skin: "lcars".into(), brightness: 40, announce: 35 });
        std::fs::write(&file, "not json").unwrap();
        assert_eq!(Config::load(&file), Config::default());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn default_file_is_under_the_config_folder() {
        assert!(default_file().ends_with("rinkdj/deck.json"));
    }
}
