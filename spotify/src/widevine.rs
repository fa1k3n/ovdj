//! Widevine on a computer whose browser does not bring it (#511): Linux on ARM, such as a Raspberry Pi.
//!
//! Spotify's player needs Widevine, Google's copy protection. Firefox on x86_64 fetches it by itself; Fedora's Chromium
//! on ARM can use it, and has none. OV DJ may not pass it on, so this computer fetches it from Google's own update
//! service, as Chrome does, once somebody has asked for it (`STREAMING SPOTIFY FETCH`). It is kept with the login,
//! in the user's data, so a new version of the system leaves it alone.

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::time::Duration;

use ovdj_names::{Message, msg};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

/// Where Chrome's parts are asked for, and Widevine's name there.
const SERVICE: &str = "https://update.googleapis.com/service/update2/json";
const APP: &str = "oimompecagnajdejgnnjijobebaeigek";
/// It is about 20 MB; more than this is something else.
const MOST: u64 = 100 << 20;
/// A newer one is asked for when the one here is this old: Spotify stops taking old ones after some months.
const OLD: Duration = Duration::from_secs(7 * 24 * 3600);
/// The files that are used; the rest of the package is only for Chrome.
const MANIFEST: &str = "manifest.json";

/// The module this computer needs.
#[derive(Clone, Debug, PartialEq)]
pub struct Module {
    /// As Google writes the processor.
    pub arch: &'static str,
    pub service: String,
}

/// What has to be fetched before Spotify can play, on this kind of computer: `os` and `arch` as in `std::env::consts`.
pub fn needed(os: &str, arch: &str) -> Option<Module> {
    (os == "linux" && arch == "aarch64").then(|| Module { arch: "arm64", service: SERVICE.into() })
}

/// Its folder in Spotify's.
pub fn folder(dir: &Path) -> PathBuf {
    dir.join("WidevineCdm")
}

impl Module {
    fn library(&self) -> String {
        format!("_platform_specific/linux_{}/libwidevinecdm.so", self.arch)
    }

    /// The version that is here, whole.
    pub fn version(&self, dir: &Path) -> Option<String> {
        let at = folder(dir);
        let v: Value = serde_json::from_slice(&std::fs::read(at.join(MANIFEST)).ok()?).ok()?;
        at.join(self.library()).is_file().then(|| v["version"].as_str().map(String::from))?
    }

    /// Whether it is time to look for a newer one.
    pub fn old(&self, dir: &Path) -> bool {
        let looked = std::fs::metadata(folder(dir)).and_then(|m| m.modified()).ok();
        looked.and_then(|t| t.elapsed().ok()).is_some_and(|t| t > OLD)
    }

    /// Fetch the newest, unless it is the one that is here. Whatever goes wrong, the one that is here stays.
    pub async fn fetch(&self, http: &reqwest::Client, dir: &Path) -> Result<String, Message> {
        let away = |e: reqwest::Error| msg!("spotify.module_away", why = e.without_url().to_string(), engine = ovdj_names::ENGINE);
        let odd = |why: &str| msg!("spotify.module_odd", why = why);
        let ask = json!({"request": {
            "@os": "linux", "@updater": "chromium", "protocol": "3.1", "updaterversion": "140.0.0.0", "acceptformat": "crx3",
            "arch": self.arch, "os": {"arch": self.arch, "platform": "Linux"},
            "app": [{"appid": APP, "installsource": "ondemand", "updatecheck": {}, "version": "0.0.0.0"}],
        }});
        let answer = http.post(&self.service).json(&ask).send().await.and_then(|r| r.error_for_status()).map_err(away)?.text().await.map_err(away)?;
        // a line that is no JSON comes first
        let answer: Value = answer.find('{').and_then(|at| serde_json::from_str(&answer[at..]).ok()).ok_or_else(|| odd("no JSON"))?;
        let found = &answer["response"]["app"][0]["updatecheck"];
        let package = &found["manifest"]["packages"]["package"][0];
        let (Some(version), Some(name), Some(sum)) =
            (found["manifest"]["version"].as_str(), package["name"].as_str(), package["hash_sha256"].as_str())
        else {
            return Err(odd(found["status"].as_str().unwrap_or("no version")));
        };
        if self.version(dir).as_deref() == Some(version) {
            // looked for today
            let _ = std::fs::File::open(folder(dir)).and_then(|f| f.set_modified(std::time::SystemTime::now()));
            return Ok(version.into());
        }
        // never without TLS, which the service offers too
        let scheme = self.service.split_once("//").map_or("https:", |(s, _)| s);
        let bases = || found["urls"]["url"].as_array().into_iter().flatten().filter_map(|u| u["codebase"].as_str()).filter(|u| u.starts_with(scheme));
        let base = bases().find(|u| u.starts_with("https://dl.google.com/")).or_else(|| bases().next()).ok_or_else(|| odd("no address"))?;
        let mut r =
            http.get(format!("{base}{name}")).timeout(Duration::from_secs(900)).send().await.and_then(|r| r.error_for_status()).map_err(away)?;
        let mut package = Vec::new();
        while let Some(part) = r.chunk().await.map_err(away)? {
            package.extend_from_slice(&part);
            if package.len() as u64 > MOST {
                return Err(odd("too large"));
            }
        }
        if Sha256::digest(&package).iter().map(|b| format!("{b:02x}")).collect::<String>() != sum.to_ascii_lowercase() {
            return Err(odd("SHA-256"));
        }
        let (me, to) = (self.clone(), dir.to_path_buf());
        let put = tokio::task::spawn_blocking(move || me.unpack(package, &to)).await.map_err(|e| odd(&e.to_string()))?;
        put.map_err(|e| odd(&e.to_string()))?;
        self.version(dir).ok_or_else(|| odd("no module in it"))
    }

    /// A signed head and then a zip, which is read from its end. Beside the old one first, so that a power cut leaves one of the two.
    fn unpack(&self, package: Vec<u8>, dir: &Path) -> std::io::Result<()> {
        let (new, at) = (dir.join("WidevineCdm.new"), folder(dir));
        let _ = std::fs::remove_dir_all(&new);
        let mut zip = zip::ZipArchive::new(Cursor::new(package))?;
        for name in [MANIFEST.to_string(), "LICENSE".into(), self.library()] {
            let to = new.join(&name);
            std::fs::create_dir_all(to.parent().expect("in a folder"))?;
            let mut out = std::fs::File::create(to)?;
            std::io::copy(&mut zip.by_name(&name)?.take(MOST), &mut out)?;
            out.sync_all()?;
        }
        let _ = std::fs::remove_dir_all(&at);
        std::fs::rename(new, at)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Write;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::*;

    /// A stand-in for Google's service: the version it has, and whether its package is the one it promises.
    pub(crate) async fn service(version: &'static str, honest: bool) -> Module {
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for (name, text) in [
            (MANIFEST, format!(r#"{{"version":"{version}"}}"#)),
            ("LICENSE", "Google's".into()),
            ("_platform_specific/linux_arm64/libwidevinecdm.so", "module".into()),
            ("../outside", "x".into()),
        ] {
            z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(text.as_bytes()).unwrap();
        }
        let package = [b"Cr24 a signed head".to_vec(), z.finish().unwrap().into_inner()].concat();
        let sum: String = Sha256::digest(&package).iter().map(|b| format!("{b:02x}")).collect();
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let at = format!("http://{}/", l.local_addr().unwrap());
        let list = json!({"response": {"app": [{"updatecheck": {"status": "ok", "urls": {"url": [{"codebase": at}]},
            "manifest": {"version": version, "packages": {"package": [{"name": "w.crx3", "hash_sha256": if honest { sum } else { "0".repeat(64) }}]}}}}]}});
        let list = format!(")]}}'\n{list}").into_bytes();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let mut head = vec![0; 8192];
                let n = s.read(&mut head).await.unwrap_or(0);
                let body = if head[..n].starts_with(b"GET /w.crx3 ") { &package } else { &list };
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len()).as_bytes()).await;
                let _ = s.write_all(body).await;
            }
        });
        Module { arch: "arm64", service: at }
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ovdj-test-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Requirements: SP-18.
    // only Linux fetches it, and Windows opens no folder to set its date
    #[cfg(not(windows))]
    #[tokio::test]
    async fn the_module_is_fetched_checked_and_kept() {
        let (dir, http) = (temp("widevine"), reqwest::Client::new());
        let one = service("1.0", true).await;
        assert_eq!((one.version(&dir), one.old(&dir)), (None, false));
        assert_eq!(&*one.fetch(&http, &dir).await.unwrap(), "1.0");
        assert_eq!(one.version(&dir).as_deref(), Some("1.0"));
        assert!(folder(&dir).join("LICENSE").exists() && !dir.join("outside").exists() && !dir.join("WidevineCdm.new").exists());
        // one that is not what was promised changes nothing
        let e = service("2.0", false).await.fetch(&http, &dir).await.unwrap_err();
        assert!(e.contains("SHA-256"), "{e}");
        assert_eq!(one.version(&dir).as_deref(), Some("1.0"));
        // nor does a service that is gone
        let gone = Module { arch: "arm64", service: "http://127.0.0.1:9/".into() };
        assert!(gone.fetch(&http, &dir).await.unwrap_err().contains("Google"));
        // a newer one takes its place; an old one is looked at again
        let eight_days_ago = std::time::SystemTime::now() - Duration::from_secs(8 * 24 * 3600);
        std::fs::File::open(folder(&dir)).unwrap().set_modified(eight_days_ago).unwrap();
        assert!(one.old(&dir));
        one.fetch(&http, &dir).await.unwrap();
        assert!(!one.old(&dir));
        assert_eq!(service("2.0", true).await.fetch(&http, &dir).await.unwrap(), "2.0");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[cfg(any(target_os = "linux", windows))]
    /// What a page in the player's browser says when it asks Widevine for a licence, which only a module that runs can do.
    async fn a_page_asks_for_a_licence(dir: &Path, module: Option<&Path>) -> String {
        use crate::browser::{Kind, find, prepare, spawn};
        const PAGE: &str = r#"<script>(async () => { let said;
            try {
                const c = [{ initDataTypes: ["cenc"], audioCapabilities: [{ contentType: 'audio/mp4; codecs="mp4a.40.2"' }] }];
                const s = (await (await navigator.requestMediaKeySystemAccess("com.widevine.alpha", c)).createMediaKeys()).createSession();
                const asked = new Promise((r) => { s.onmessage = (e) => r("licence-asked"); });
                await s.generateRequest("cenc", Uint8Array.from(atob("AAAAMnBzc2gAAAAA7e+LqXnWSs6jyCfc1R0h7QAAABISEAAAAAAAAAAAAAAAAAAAAAA="), (c) => c.charCodeAt(0)));
                said = await asked;
            } catch (e) { said = "error-" + e.name; }
            fetch("/said/" + said); })()</script>"#;
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}/", l.local_addr().unwrap());
        let profile = dir.join("profile");
        prepare(Kind::Chromium, &profile, module).unwrap();
        let mut child = spawn(Kind::Chromium, &find(Kind::Chromium).expect("a browser"), &profile, &url, false, &[]).unwrap();
        let said = tokio::time::timeout(Duration::from_secs(600), async {
            loop {
                let (mut s, _) = l.accept().await.unwrap();
                let mut head = vec![0; 8192];
                let n = s.read(&mut head).await.unwrap_or(0);
                let path = String::from_utf8_lossy(&head[..n]).split(' ').nth(1).unwrap_or("").to_string();
                let _ = s
                    .write_all(
                        format!("HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{PAGE}", PAGE.len())
                            .as_bytes(),
                    )
                    .await;
                if let Some(said) = path.strip_prefix("/said/") {
                    return said.to_string();
                }
            }
        })
        .await;
        // the process we started is the browser for as long as it runs: the service looks at it, and Windows' tap listens to it
        let runs = child.try_wait().unwrap().is_none();
        let _ = child.kill();
        let _ = child.wait();
        assert!(runs, "the browser went on in another process");
        said.expect("the page says something")
    }

    /// The real thing, with Google's service and Chromium: `cargo test -p ovdj-spotify --all-features -- --ignored`.
    /// Requirements: SP-18.
    #[cfg(target_os = "linux")]
    #[tokio::test]
    #[ignore = "needs the internet and Chromium"]
    async fn chromium_runs_the_module_from_google() {
        let arch = if cfg!(target_arch = "aarch64") { "arm64" } else { "x64" };
        let (dir, module) = (temp("chromium"), Module { arch, service: SERVICE.into() });
        println!("Widevine {}", module.fetch(&reqwest::Client::new(), &dir).await.unwrap());
        let said = a_page_asks_for_a_licence(&dir, Some(&folder(&dir))).await;
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!(said, "licence-asked");
    }

    /// Edge as Windows has it, without a window and with a profile of its own: CI runs it on Windows.
    /// Requirements: SP-19.
    #[cfg(windows)]
    #[tokio::test]
    #[ignore = "needs the internet and Edge"]
    async fn edge_brings_widevine() {
        let dir = temp("edge");
        let said = a_page_asks_for_a_licence(&dir, None).await;
        let _ = std::fs::remove_dir_all(dir);
        assert_eq!(said, "licence-asked");
    }

    #[test]
    fn only_linux_on_arm_needs_it() {
        assert_eq!(needed("linux", "aarch64").unwrap().arch, "arm64");
        assert_eq!((needed("linux", "x86_64"), needed("macos", "aarch64"), needed("windows", "x86_64")), (None, None, None));
    }
}
