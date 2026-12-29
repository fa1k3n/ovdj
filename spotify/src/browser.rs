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
//! Browsers, chosen in [`find`]: Firefox on Linux, which fetches Widevine by itself on x86_64; Chromium on ARM, with the Widevine that
//! [`widevine`](super::widevine) fetched (#511); on Windows Edge, which
//! every Windows 10 and 11 has, or Chrome, which both bring Widevine (#144).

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

/// The two families: how they are set up and started differs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Firefox,
    /// Also Chrome and Edge.
    Chromium,
}

impl Kind {
    /// The one for this computer: Chromium where Widevine had to be fetched for it, and on Windows.
    pub fn of(os: &str, module: bool) -> Kind {
        if module || os == "windows" { Kind::Chromium } else { Kind::Firefox }
    }
}

/// The browser that runs the player.
pub fn find(kind: Kind) -> Option<PathBuf> {
    if let Some(b) = std::env::var_os("OVDJ_BROWSER") {
        return Some(PathBuf::from(b));
    }
    if cfg!(windows) && kind == Kind::Chromium {
        return on_windows(|v| std::env::var_os(v).map(PathBuf::from)).into_iter().find(|p| p.is_file());
    }
    let names: &[&str] = match kind {
        Kind::Firefox => &["firefox"],
        Kind::Chromium => &["chromium-browser", "chromium"],
    };
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).flat_map(|d| names.iter().map(move |n| d.join(n))).find(|p| p.is_file())
}

/// Where Edge and Chrome are on Windows, in the order they are tried. They are not on the PATH.
fn on_windows(var: impl Fn(&str) -> Option<PathBuf>) -> Vec<PathBuf> {
    ["Microsoft/Edge/Application/msedge.exe", "Google/Chrome/Application/chrome.exe"]
        .iter()
        .flat_map(|p| ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"].iter().filter_map(|v| Some(var(v)?.join(p))).collect::<Vec<_>>())
        .collect()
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

/// Make the profile, and stop a browser left running in it by a server that did not stop cleanly. `module` is where Widevine is, when it was
/// fetched for Chromium.
pub fn prepare(kind: Kind, profile: &Path, module: Option<&Path>) -> std::io::Result<()> {
    std::fs::create_dir_all(profile)?;
    kill_stale(profile);
    for lock in ["lock", ".parentlock", "parent.lock", "SingletonLock", "SingletonCookie", "SingletonSocket"] {
        let _ = std::fs::remove_file(profile.join(lock));
    }
    match kind {
        Kind::Firefox => std::fs::write(profile.join("user.js"), user_js()),
        // what Chrome's own updater leaves for the next start, and Chromium reads too
        Kind::Chromium => {
            let Some(module) = module else { return Ok(()) };
            std::fs::create_dir_all(profile.join("WidevineCdm"))?;
            let hint = serde_json::json!({ "Path": std::path::absolute(module)? }).to_string();
            std::fs::write(profile.join("WidevineCdm/latest-component-updated-widevine-cdm"), hint)
        }
    }
}

/// Sound without a click, no first-run pages, no slowing down of a page nobody looks at, and none of what a player has no use for.
const CHROMIUM: &[&str] = &[
    "--autoplay-policy=no-user-gesture-required",
    "--no-first-run",
    "--no-default-browser-check",
    "--password-store=basic",
    "--disable-background-timer-throttling",
    "--disable-backgrounding-occluded-windows",
    "--disable-renderer-backgrounding",
    "--disable-extensions",
    "--disable-sync",
    "--disable-gpu",
];

/// The command line for the player's browser.
pub fn args(kind: Kind, profile: &Path, url: &str, window: bool) -> Vec<String> {
    if kind == Kind::Chromium {
        let headless = (!window).then(|| "--headless=new".to_string());
        let own = CHROMIUM.iter().map(|a| a.to_string()).chain(headless);
        return [format!("--user-data-dir={}", profile.display())].into_iter().chain(own).chain([url.into()]).collect();
    }
    let mut a = vec!["--new-instance".to_string(), "--no-remote".into(), "--profile".into(), profile.display().to_string()];
    if !window {
        a.push("--headless".into());
    }
    a.push(url.into());
    a
}

pub fn spawn(kind: Kind, bin: &Path, profile: &Path, url: &str, window: bool, env: &[(String, String)]) -> std::io::Result<Child> {
    Command::new(bin)
        .args(args(kind, profile, url, window))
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
        if (cmd.contains("--profile") || cmd.contains("--user-data-dir")) && cmd.contains(&needle) {
            tracing::info!("spotify: stopping a player browser left from before (pid {pid})");
            let _ = Command::new("kill").arg(pid.to_string()).status();
        }
    }
}

/// On Windows none is left: the browser ends with us (tap/windows.rs).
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
        assert_eq!(args(Kind::Firefox, p, "http://127.0.0.1:5271/spotify/player?key=k", false).iter().filter(|a| *a == "--headless").count(), 1);
        assert!(!args(Kind::Firefox, p, "u", true).contains(&"--headless".to_string()));
        assert_eq!(args(Kind::Firefox, p, "u", true).last().map(String::as_str), Some("u"));

        let dir = std::env::temp_dir().join(format!("ovdj-test-profile-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".parentlock"), "").unwrap();
        prepare(Kind::Firefox, &dir, None).unwrap();
        assert!(!dir.join(".parentlock").exists(), "a stale lock goes");
        assert_eq!(std::fs::read_to_string(dir.join("user.js")).unwrap(), js);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Requirements: SP-18.
    #[test]
    fn chromium_gets_the_module_and_its_own_command_line() {
        let dir = std::env::temp_dir().join(format!("ovdj-test-chromium-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // a lock left behind is a link to nowhere
        #[cfg(unix)]
        std::os::unix::fs::symlink("gone-123", dir.join("SingletonLock")).unwrap();
        prepare(Kind::Chromium, &dir, Some(Path::new("/data/spotify/WidevineCdm"))).unwrap();
        assert!(dir.join("SingletonLock").symlink_metadata().is_err());
        let hint = std::fs::read_to_string(dir.join("WidevineCdm/latest-component-updated-widevine-cdm")).unwrap();
        #[cfg(unix)]
        assert_eq!(hint, r#"{"Path":"/data/spotify/WidevineCdm"}"#);
        #[cfg(windows)]
        assert!(hint.contains("WidevineCdm"));
        let a = args(Kind::Chromium, Path::new("/p"), "http://u", false);
        assert_eq!((a[0].as_str(), a.last().unwrap().as_str()), ("--user-data-dir=/p", "http://u"));
        assert!(a.contains(&"--headless=new".to_string()));
        assert!(!args(Kind::Chromium, Path::new("/p"), "http://u", true).iter().any(|a| a.contains("headless")));
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Requirements: SP-19.
    #[test]
    fn windows_has_edge_and_else_chrome_and_they_bring_widevine() {
        assert_eq!((Kind::of("windows", false), Kind::of("linux", false), Kind::of("linux", true)), (Kind::Chromium, Kind::Firefox, Kind::Chromium));
        let all = on_windows(|v| (v != "LOCALAPPDATA").then(|| PathBuf::from(v)));
        assert_eq!(all.len(), 4, "a folder that Windows does not name is left out");
        assert!(all[0].ends_with("ProgramFiles(x86)/Microsoft/Edge/Application/msedge.exe"), "{all:?}");
        assert!(all[2].ends_with("ProgramFiles(x86)/Google/Chrome/Application/chrome.exe"), "{all:?}");
        let dir = std::env::temp_dir().join(format!("ovdj-test-edge-{}", std::process::id()));
        prepare(Kind::Chromium, &dir, None).unwrap();
        assert!(!dir.join("WidevineCdm").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
