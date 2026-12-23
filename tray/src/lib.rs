//! What the tray program does that is not Windows itself: which options the server gets, as `ovdj-engine-start` gives them on
//! Linux, when it is started again, and its log.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The log is started anew when it is larger, and the old one kept beside it.
pub const LOG_MAX: u64 = 5_000_000;

/// The folders the server needs.
pub struct Folders {
    /// Where the programs are: `web` and `default.toml` are there too.
    pub app: PathBuf,
    /// `%APPDATA%\ovdj`: the venue's setup, the state and the log.
    pub own: PathBuf,
    /// The user's Music folder.
    pub music: Option<PathBuf>,
}

impl Folders {
    pub fn setup(&self) -> PathBuf {
        self.own.join("default.toml")
    }
    pub fn log(&self) -> PathBuf {
        self.own.join("ovdj.log")
    }

    /// The server's options. With a setup of one's own that says it all; without, the shipped one, the Music folder, this
    /// computer only, and OVR at the first start.
    pub fn options(&self) -> Vec<OsString> {
        let mut o: Vec<OsString> = vec!["--sound".into(), "--stop-with-stdin".into(), "--web".into(), self.app.join("web").into()];
        if self.setup().is_file() {
            return o;
        }
        o.extend(["--config".into(), self.app.join("default.toml").into(), "--ovr".into()]);
        if let Some(m) = self.music.as_ref().filter(|m| m.is_dir()) {
            o.extend(["--media".into(), m.into()]);
        }
        o
    }

    /// The setup to change: the shipped one is copied the first time, with the Music folder in it, as `default.toml` alone
    /// says it all from then on.
    pub fn own_setup(&self) -> std::io::Result<PathBuf> {
        let to = self.setup();
        if !to.is_file() {
            std::fs::create_dir_all(&self.own)?;
            let mut text = std::fs::read_to_string(self.app.join("default.toml"))?;
            if let Some(m) = self.music.as_ref().filter(|m| m.is_dir()) {
                // A single-quoted TOML string takes a Windows path as it is.
                text = text.replacen("# media = \"/srv/ovdj/media\"", &format!("media = '{}'", m.display()), 1);
            }
            std::fs::write(&to, text)?;
        }
        Ok(to)
    }
}

/// The log to write on: a large one goes to `ovdj.old.log` first.
pub fn open_log(path: &Path) -> std::io::Result<std::fs::File> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    if std::fs::metadata(path).is_ok_and(|m| m.len() > LOG_MAX) {
        std::fs::rename(path, path.with_extension("old.log"))?;
    }
    std::fs::OpenOptions::new().create(true).append(true).open(path)
}

/// When a server that stopped is started again: after 2 s, but not a fifth time within a minute, as then it stops at once
/// for a reason that stays (a mistake in the setup, a port that is taken).
#[derive(Default)]
pub struct Again {
    /// How long each of the latest runs lasted.
    short: u32,
}

impl Again {
    pub const WAIT: Duration = Duration::from_secs(2);

    /// The server ran this long and stopped: whether to start it again.
    pub fn after(&mut self, ran: Duration) -> bool {
        self.short = if ran < Duration::from_secs(15) { self.short + 1 } else { 0 };
        self.short < 5
    }
}

/// What the server said last, for the message when it does not start: the last lines of the log.
pub fn last_words(log: &Path) -> String {
    let text = std::fs::read(log).map(|b| String::from_utf8_lossy(&b[b.len().saturating_sub(4_000)..]).into_owned()).unwrap_or_default();
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(3)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folders(dir: &Path) -> Folders {
        let f = Folders { app: dir.join("app"), own: dir.join("ovdj"), music: Some(dir.join("Music")) };
        std::fs::create_dir_all(&f.app).unwrap();
        std::fs::write(f.app.join("default.toml"), include_str!("../../ovcp/default.example.toml")).unwrap();
        f
    }

    /// Requirements: RP-124.
    #[test]
    fn the_shipped_setup_until_there_is_one_of_ones_own() {
        let dir = tempfile::tempdir().unwrap();
        let f = folders(dir.path());
        let words = |f: &Folders| f.options().iter().map(|o| o.to_string_lossy().into_owned()).collect::<Vec<_>>().join(" ");
        assert!(words(&f).contains("--config") && words(&f).contains("--ovr"));
        assert!(!words(&f).contains("--media"), "no Music folder: the demo clips");
        std::fs::create_dir(dir.path().join("Music")).unwrap();
        assert!(words(&f).contains("--media"));

        let own = f.own_setup().unwrap();
        let text = std::fs::read_to_string(&own).unwrap();
        // by line: Windows ends them with \r\n
        let media = format!("media = '{}'", dir.path().join("Music").display());
        assert!(text.lines().any(|l| l == media), "{text}");
        assert!(!words(&f).contains("--config") && !words(&f).contains("--ovr") && words(&f).contains("--sound"));
        std::fs::write(&own, "# mine").unwrap();
        f.own_setup().unwrap();
        assert_eq!(std::fs::read_to_string(&own).unwrap(), "# mine", "never over one's own");
    }

    /// Requirements: RP-124.
    #[test]
    fn a_crash_starts_it_again_and_a_mistake_in_the_setup_does_not_go_on_for_ever() {
        let mut a = Again::default();
        assert!((0..4).all(|_| a.after(Duration::from_secs(1))));
        assert!(!a.after(Duration::from_secs(1)));
        let mut a = Again::default();
        assert!((0..50).all(|i| a.after(Duration::from_secs(if i % 3 == 0 { 3_600 } else { 1 }))), "a crash now and then");
    }

    #[test]
    fn a_large_log_is_put_aside() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("a/ovdj.log");
        use std::io::Write;
        open_log(&log).unwrap().write_all(b"one\n\ntwo\nthree\nfour\n").unwrap();
        assert_eq!(last_words(&log), "two\nthree\nfour");
        std::fs::File::options().write(true).open(&log).unwrap().set_len(LOG_MAX + 1).unwrap();
        open_log(&log).unwrap();
        assert_eq!(std::fs::metadata(&log).unwrap().len(), 0);
        assert!(log.with_extension("old.log").exists());
    }
}
