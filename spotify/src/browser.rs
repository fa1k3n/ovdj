//! Spotify's own web player as a producer (SP-11), in the spirit of CasparCG's HTML producer.
//!
//! Spotify plays only through its own players. The server runs its web player (the Web Playback SDK, with the browser's
//! DRM) in a browser of its own: a separate profile, without a window
//! unless asked, and with its sound going into the [tap](super::tap) and from there through the server's mix.
//!
//! The server serves the page (`player.html`) at `/spotify/player` and drives it over the WebSocket at
//! `/spotify/player/ws` with [`ToPage`]; the page answers with [`FromPage`]. A key in the address keeps other
//! pages out. Nothing in this protocol depends on the platform; only the launch below does.
//!
//! Browsers: Firefox on Linux, which carries Widevine on x86_64 (not on ARM: [`no_player`](super::no_player)). Windows will use Edge or Chrome
//! (`--user-data-dir`, `--autoplay-policy=no-user-gesture-required`); [`find`] is where that goes.

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use serde::{Deserialize, Serialize};

/// The player page; the server serves it.
pub fn page() -> String {
    include_str!("player.html").replace("%PRODUCT%", ovdj_names::PRODUCT)
}

/// Server to page, one JSON object per WebSocket message.
#[derive(Serialize, Debug, Clone, PartialEq)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ToPage {
    /// An access token for the player, when it asks.
    Token {
        token: String,
    },
    /// Load a track at `ms`; play it, or hold it paused there (cued) when `play` is false.
    Load {
        uri: String,
        ms: u32,
        play: bool,
    },
    Pause,
    Resume,
}

/// Page to server.
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "ev", rename_all = "snake_case")]
pub enum FromPage {
    /// The player is registered with Spotify as a device.
    Ready {
        device: String,
    },
    /// The player lost its connection to Spotify.
    NotReady,
    /// The player wants a fresh access token.
    Token,
    /// A load finished: the track plays (or is cued) after `took` ms.
    Loaded {
        uri: String,
        took: u64,
    },
    /// Something failed. `kind`: init (no DRM), auth, account (no Premium), playback or load.
    Error {
        kind: String,
        message: String,
        #[serde(default)]
        uri: Option<String>,
    },
    Log {
        text: String,
    },
}

/// The browser that runs the player.
pub fn find() -> Option<PathBuf> {
    if let Some(b) = std::env::var_os("OVDJ_BROWSER") {
        return Some(PathBuf::from(b));
    }
    let names: &[&str] = if cfg!(windows) { &["firefox.exe"] } else { &["firefox"] };
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// Firefox settings for the player's profile: DRM on without asking, sound without a click, no first-run pages,
/// and no slowing down of a page nobody looks at.
pub fn user_js() -> String {
    [
        ("media.eme.enabled", "true"),
        ("media.gmp-widevinecdm.enabled", "true"),
        ("media.gmp-widevinecdm.visible", "true"),
        ("media.gmp-manager.updateEnabled", "true"),
        ("media.autoplay.default", "0"),
        ("media.autoplay.blocking_policy", "0"),
        ("media.block-autoplay-until-in-foreground", "false"),
        ("dom.timeout.enable_budget_timer_throttling", "false"),
        ("dom.min_background_timeout_value", "4"),
        ("browser.shell.checkDefaultBrowser", "false"),
        ("browser.startup.homepage_override.mstone", "\"ignore\""),
        ("browser.aboutwelcome.enabled", "false"),
        ("browser.sessionstore.resume_from_crash", "false"),
        ("browser.tabs.warnOnClose", "false"),
        ("datareporting.policy.dataSubmissionEnabled", "false"),
        ("toolkit.telemetry.reportingpolicy.firstRun", "false"),
        ("app.update.auto", "false"),
    ]
    .iter()
    .map(|(k, v)| format!("user_pref(\"{k}\", {v});\n"))
    .collect()
}

/// Make the profile, and stop a browser left running in it by a server that did not stop cleanly.
pub fn prepare(profile: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(profile)?;
    kill_stale(profile);
    for lock in ["lock", ".parentlock", "parent.lock"] {
        let _ = std::fs::remove_file(profile.join(lock));
    }
    std::fs::write(profile.join("user.js"), user_js())
}

/// The command line for the player's browser.
pub fn args(profile: &Path, url: &str, window: bool) -> Vec<String> {
    let mut a = vec!["--new-instance".to_string(), "--no-remote".into(), "--profile".into(), profile.display().to_string()];
    if !window {
        a.push("--headless".into());
    }
    a.push(url.into());
    a
}

pub fn spawn(bin: &Path, profile: &Path, url: &str, window: bool, env: &[(String, String)]) -> std::io::Result<Child> {
    Command::new(bin)
        .args(args(profile, url, window))
        .envs(env.iter().map(|(k, v)| (k, v)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
}

#[cfg(target_os = "linux")]
fn kill_stale(profile: &Path) {
    let needle = profile.display().to_string();
    let Ok(procs) = std::fs::read_dir("/proc") else { return };
    for p in procs.flatten() {
        let Some(pid) = p.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else { continue };
        let Ok(cmd) = std::fs::read(p.path().join("cmdline")) else { continue };
        let cmd = String::from_utf8_lossy(&cmd).replace('\0', " ");
        if cmd.contains("--profile") && cmd.contains(&needle) {
            tracing::info!("spotify: stopping a player browser left from before (pid {pid})");
            let _ = Command::new("kill").arg(pid.to_string()).status();
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn kill_stale(_profile: &Path) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages() {
        let load = serde_json::to_string(&ToPage::Load { uri: "spotify:track:x".into(), ms: 30000, play: false }).unwrap();
        assert_eq!(load, r#"{"op":"load","uri":"spotify:track:x","ms":30000,"play":false}"#);
        assert_eq!(serde_json::to_string(&ToPage::Pause).unwrap(), r#"{"op":"pause"}"#);
        let ready: FromPage = serde_json::from_str(r#"{"ev":"ready","device":"d1"}"#).unwrap();
        assert_eq!(ready, FromPage::Ready { device: "d1".into() });
        let err: FromPage = serde_json::from_str(r#"{"ev":"error","kind":"account","message":"Premium needed"}"#).unwrap();
        assert_eq!(err, FromPage::Error { kind: "account".into(), message: "Premium needed".into(), uri: None });
        assert!(serde_json::from_str::<FromPage>(r#"{"ev":"nonsense"}"#).is_err());
    }

    #[test]
    fn the_profile_and_the_command_line() {
        let js = user_js();
        assert!(js.contains("user_pref(\"media.eme.enabled\", true);"));
        assert!(js.contains("user_pref(\"browser.startup.homepage_override.mstone\", \"ignore\");"));
        let p = Path::new("/data/spotify/player-profile");
        assert_eq!(args(p, "http://127.0.0.1:5271/spotify/player?key=k", false).iter().filter(|a| *a == "--headless").count(), 1);
        assert!(!args(p, "u", true).contains(&"--headless".to_string()));
        assert_eq!(args(p, "u", true).last().map(String::as_str), Some("u"));

        let dir = std::env::temp_dir().join(format!("ovdj-test-profile-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".parentlock"), "").unwrap();
        prepare(&dir).unwrap();
        assert!(!dir.join(".parentlock").exists(), "a stale lock goes");
        assert_eq!(std::fs::read_to_string(dir.join("user.js")).unwrap(), js);
        let _ = std::fs::remove_dir_all(dir);
    }
}
