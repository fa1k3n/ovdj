//! The disk (#462): the files in DATA, and the folder of the venue's own scripts. What is kept, and how it is put back, is for the
//! rules ([`crate::state`], [`crate::playlog`]); here it is only written and read. The hub has it as a [`Store`].

use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};

use ovdj_store::{Loaded, Saver};

use crate::door::{LogFile, LogStore, SessionFile, State, Store, slug};
use crate::instance::MAX_TEXT;

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

/// The files in DATA.
pub struct DiskStore {
    data: PathBuf,
    sessions: PathBuf,
    saver: Saver,
    plays: LogFile,
    warnings: Arc<Mutex<Vec<String>>>,
}

pub const STATE_FILE: &str = "ovcp-state.json";
/// The paired screens and their tokens, readable by the server's user only.
pub const SCREENS_FILE: &str = "ovcp-screens.json";
/// The streaming tracks learned (#42).
pub const TRACKS_FILE: &str = "ovcp-streaming-tracks.json";
/// The files' Spotify tracks, confirmed here (#176).
pub const MATCHES_FILE: &str = "ovcp-spotify-matches.json";
/// The venues' lists of songs (#178).
pub const VENUES_FILE: &str = "ovcp-venues.json";
const SESSION_EXT: &str = ".ovcp.json";

/// The files of DATA from before the protocol's new name (#307), `rcp-*` and `sessions/*.rcp.json` with their backups, get
/// their new names once; one that is there under the new name already is left. What was done, to be told.
fn move_rcp_files(data: &Path) -> Vec<String> {
    let mut said = Vec::new();
    let mut moved = 0;
    for (dir, own) in [(data.to_path_buf(), true), (data.join("sessions"), false)] {
        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let new = match name.strip_prefix("rcp-") {
                Some(rest) if own => format!("ovcp-{rest}"),
                _ if !own && (name.ends_with(".rcp.json") || name.ends_with(".rcp.json.bak")) => {
                    let at = name.rfind(".rcp.json").unwrap_or(0);
                    format!("{}{SESSION_EXT}{}", &name[..at], &name[at + ".rcp.json".len()..])
                }
                _ => continue,
            };
            let to = dir.join(new);
            if to.exists() {
                continue;
            }
            match std::fs::rename(e.path(), &to) {
                Ok(()) => moved += 1,
                Err(err) => said.push(format!("could not move {} to {}: {err}", e.path().display(), to.display())),
            }
        }
    }
    if moved > 0 {
        said.push(format!("{moved} files in {} have their new names (rcp is ovcp now)", data.display()));
    }
    said
}

impl DiskStore {
    /// Open DATA (made if missing) and read the saved state.
    pub fn open(data: &Path) -> std::io::Result<(DiskStore, Loaded<State>)> {
        let sessions = data.join("sessions");
        std::fs::create_dir_all(&sessions)?;
        for m in move_rcp_files(data) {
            eprintln!("{m}");
        }
        let path = data.join(STATE_FILE);
        let loaded = ovdj_store::load::<State>(&path);
        let warnings: Arc<Mutex<Vec<String>>> = Arc::default();
        let w = warnings.clone();
        let saver = Saver::new(path, move |e| {
            eprintln!("{e}");
            lock(&w).push(e);
        });
        let w = warnings.clone();
        let plays = play_log(data, move |e| lock(&w).push(e));
        Ok((DiskStore { data: data.to_path_buf(), sessions, saver, plays, warnings }, loaded))
    }

    fn path(&self, name: &str) -> PathBuf {
        self.sessions.join(format!("{}{SESSION_EXT}", slug(name)))
    }
}

fn secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl Store for DiskStore {
    fn put_state(&mut self, json: String) {
        self.saver.save(json);
    }

    fn flush(&mut self) {
        self.saver.flush();
        self.plays.flush();
    }

    fn play_log(&self) -> LogFile {
        self.plays.clone()
    }

    fn list(&mut self) -> Vec<SessionFile> {
        let mut out: Vec<SessionFile> = std::fs::read_dir(&self.sessions)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(SESSION_EXT))
            .filter_map(|e| {
                let text = std::fs::read_to_string(e.path()).ok()?;
                serde_json::from_str(&text).map_err(|err| eprintln!("skipping {}: {err}", e.path().display())).ok()
            })
            .collect();
        out.sort_by(|a, b| b.saved.cmp(&a.saved).then_with(|| a.name.cmp(&b.name)));
        out
    }

    fn exists(&mut self, name: &str) -> bool {
        let p = self.path(name);
        p.exists() || ovdj_store::backup_of(&p).exists()
    }

    fn read(&mut self, name: &str) -> Loaded<SessionFile> {
        ovdj_store::load(&self.path(name))
    }

    fn write(&mut self, mut file: SessionFile) -> Result<(), String> {
        file.saved = secs();
        let path = self.path(&file.name);
        let json = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
        ovdj_store::write_atomic(&path, json.as_bytes(), true).map_err(|e| format!("cannot save {}: {e}", path.display()))
    }

    fn delete(&mut self, name: &str) -> Result<bool, String> {
        let p = self.path(name);
        let mut found = false;
        for f in [ovdj_store::backup_of(&p), p] {
            match std::fs::remove_file(&f) {
                Ok(()) => found = true,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("cannot delete {}: {e}", f.display())),
            }
        }
        Ok(found)
    }

    fn take_warning(&mut self) -> Option<String> {
        lock(&self.warnings).pop()
    }

    fn screens(&mut self) -> Result<Option<String>, String> {
        match ovdj_store::load::<serde_json::Value>(&self.data.join(SCREENS_FILE)) {
            Loaded::Missing => Ok(None),
            Loaded::Ok(v) | Loaded::Recovered(v, _) => Ok(Some(v.to_string())),
            Loaded::Broken(why) => Err(why),
        }
    }

    fn put_screens(&mut self, json: String) -> Result<(), String> {
        let path = self.data.join(SCREENS_FILE);
        ovdj_store::write_private(&path, json.as_bytes()).map_err(|e| format!("cannot save {}: {e}", path.display()))
    }

    fn tracks(&mut self) -> Result<Option<String>, String> {
        match ovdj_store::load::<serde_json::Value>(&self.data.join(TRACKS_FILE)) {
            Loaded::Missing => Ok(None),
            Loaded::Ok(v) | Loaded::Recovered(v, _) => Ok(Some(v.to_string())),
            Loaded::Broken(why) => Err(why),
        }
    }

    fn put_tracks(&mut self, json: String) -> Result<(), String> {
        let path = self.data.join(TRACKS_FILE);
        ovdj_store::write_atomic(&path, json.as_bytes(), true).map_err(|e| format!("cannot save {}: {e}", path.display()))
    }

    fn venues(&mut self) -> Result<Option<String>, String> {
        match ovdj_store::load::<serde_json::Value>(&self.data.join(VENUES_FILE)) {
            Loaded::Missing => Ok(None),
            Loaded::Ok(v) | Loaded::Recovered(v, _) => Ok(Some(v.to_string())),
            Loaded::Broken(why) => Err(why),
        }
    }

    fn put_venues(&mut self, json: String) -> Result<(), String> {
        let path = self.data.join(VENUES_FILE);
        ovdj_store::write_atomic(&path, json.as_bytes(), true).map_err(|e| format!("cannot save {}: {e}", path.display()))
    }

    fn matches(&mut self) -> Result<Option<String>, String> {
        match ovdj_store::load::<serde_json::Value>(&self.data.join(MATCHES_FILE)) {
            Loaded::Missing => Ok(None),
            Loaded::Ok(v) | Loaded::Recovered(v, _) => Ok(Some(v.to_string())),
            Loaded::Broken(why) => Err(why),
        }
    }

    fn put_matches(&mut self, json: String) -> Result<(), String> {
        let path = self.data.join(MATCHES_FILE);
        ovdj_store::write_atomic(&path, json.as_bytes(), true).map_err(|e| format!("cannot save {}: {e}", path.display()))
    }
}

/// The venue's own automation scripts (#335), every `*.lua` of the folder: ID and text, by name. One that cannot be read, or is
/// too large, is left out.
pub fn read_scripts(dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = e.path();
        let small = std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= MAX_TEXT as u64);
        if path.extension().is_none_or(|x| x != "lua") || !small {
            continue;
        }
        if let (Some(id), Ok(text)) = (path.file_stem().and_then(|s| s.to_str()), std::fs::read_to_string(&path)) {
            out.push((id.to_string(), text));
        }
    }
    out.sort();
    out
}

pub const LOG_FILE: &str = "ovcp-play-log.txt";
/// The number and hash of the last entry that is safely on the disk: entries missing at the end are seen by it.
pub const HEAD_FILE: &str = "ovcp-play-log.head";

enum Msg {
    Line(String, u64, String),
    /// Tell when all before is on the disk.
    Sync(mpsc::Sender<()>),
}

/// The log on the disk. Written on a thread of its own: a song must never wait for a slow card.
struct Disk {
    path: PathBuf,
    head: PathBuf,
    to: Mutex<mpsc::Sender<Msg>>,
}

impl LogStore for Disk {
    fn add(&self, line: String, n: u64, hash: &str) {
        let _ = lock(&self.to).send(Msg::Line(line, n, hash.into()));
    }

    fn flush(&self) {
        let (tx, rx) = mpsc::channel();
        let sent = lock(&self.to).send(Msg::Sync(tx));
        if sent.is_ok() {
            let _ = rx.recv();
        }
    }

    fn read(&self) -> Result<(String, Option<(u64, String)>), String> {
        let text = match std::fs::read(&self.path) {
            Ok(b) => String::from_utf8_lossy(&b).into_owned(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(format!("the play log cannot be read ({}: {e})", self.path.display())),
        };
        let head = std::fs::read_to_string(&self.head).ok();
        let head = head.as_deref().and_then(|h| h.trim().split_once(' ')).and_then(|(n, h)| Some((n.parse().ok()?, h.to_string())));
        Ok((text, head))
    }
}

/// The log in DATA. `report` is told what cannot be written.
pub fn play_log(data: &Path, report: impl Fn(String) + Send + 'static) -> LogFile {
    let (path, head) = (data.join(LOG_FILE), data.join(HEAD_FILE));
    let (to, from) = mpsc::channel::<Msg>();
    let (p, h) = (path.clone(), head.clone());
    std::thread::spawn(move || {
        // Lines that could not be written wait for the next time: the chain has no hole when the disk has room again.
        let (mut left, mut last, mut told) = (String::new(), None, false);
        while let Ok(first) = from.recv() {
            let mut done = Vec::new();
            for m in std::iter::once(first).chain(from.try_iter()) {
                match m {
                    Msg::Line(l, n, hash) => {
                        left.push_str(&l);
                        left.push('\n');
                        last = Some((n, hash));
                    }
                    Msg::Sync(tx) => done.push(tx),
                }
            }
            if !left.is_empty() {
                match append(&p, left.as_bytes()) {
                    Ok(()) => {
                        (left, told) = (String::new(), false);
                        if let Some((n, hash)) = last.take()
                            && let Err(e) = ovdj_store::write_atomic(&h, format!("{n} {hash}\n").as_bytes(), false)
                        {
                            report(format!("cannot write {}: {e}", h.display()));
                        }
                    }
                    Err(e) if !told => {
                        told = true;
                        report(format!("The play log cannot be written ({}: {e}): plays may be missing from the report", p.display()));
                    }
                    Err(_) => {}
                }
            }
            for tx in done {
                let _ = tx.send(());
            }
        }
    });
    LogFile::new(Disk { path, head, to: Mutex::new(to) })
}

/// Add to the end of the file, on a line of its own also after one that a power cut left unfinished.
fn append(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut f = std::fs::OpenOptions::new().read(true).append(true).create(true).open(path)?;
    let was = f.metadata()?.len();
    let mut end = *b"\n";
    if was > 0 {
        f.seek(SeekFrom::End(-1))?;
        f.read_exact(&mut end)?;
    }
    let all = if end == *b"\n" { bytes.to_vec() } else { [b"\n", bytes].concat() };
    let r = f.write_all(&all).and_then(|()| f.sync_all());
    if r.is_err() {
        // Half of it (a full disk) would be there twice the next time.
        let _ = f.set_len(was);
    }
    r
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::state::{SavedMatch, Show, VERSION};

    /// Requirements: RP-35, RP-36.
    #[test]
    fn the_disk_store_keeps_sessions_and_a_damaged_one_comes_from_its_backup() {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("ovdj-state-{}-{n}", std::process::id()));
        let (mut s, loaded) = DiskStore::open(&d).unwrap();
        assert!(matches!(loaded, Loaded::Missing));
        let file = |score| SessionFile {
            version: VERSION,
            name: "Final 3".into(),
            saved: 0,
            show: Show { lanes: BTreeMap::new(), match_: SavedMatch { score, ..Default::default() }, ..Default::default() },
            teams: None,
        };
        s.write(file((1, 0))).unwrap();
        s.write(file((2, 0))).unwrap();
        assert!(s.exists("final 3"));
        assert_eq!(s.list().len(), 1);
        std::fs::write(d.join("sessions/final-3.ovcp.json"), "{").unwrap();
        match s.read("Final 3") {
            Loaded::Recovered(f, why) => {
                assert_eq!(f.show.match_.score, (1, 0));
                assert!(why.contains("damaged"), "{why}");
            }
            other => panic!("{other:?}"),
        }
        assert!(s.delete("Final 3").unwrap());
        assert!(!s.delete("Final 3").unwrap());
        assert!(!s.exists("Final 3"));
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Requirements: RP-30.
    #[test]
    fn tokens_from_before_are_in_neither_the_file_nor_its_backup() {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("ovdj-tokens-{}-{n}", std::process::id()));
        let (mut s, _) = DiskStore::open(&d).unwrap();
        let old = r#"{"version":1,"screens":[{"name":"Tablet","token":"00aa11"}]}"#;
        s.put_screens(old.into()).unwrap();
        s.put_screens(old.into()).unwrap();
        let _hub = crate::hub::Hub::new(crate::core::Core::new(), crate::automation::Automation::boxed()).with_store(Box::new(s));
        let file = d.join(SCREENS_FILE);
        for f in [&file, &ovdj_store::backup_of(&file)] {
            let text = std::fs::read_to_string(f).unwrap();
            assert!(text.contains("Tablet") && !text.contains("00aa11"), "{}: {text}", f.display());
        }
        std::fs::remove_dir_all(d).unwrap();
    }

    /// Requirements: RP-154.
    #[test]
    fn the_files_from_before_ovcp_are_taken_over_once() {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("ovdj-names-{}-{n}", std::process::id()));
        std::fs::create_dir_all(d.join("sessions")).unwrap();
        let old = ["rcp-state.json", "rcp-state.json.bak", "rcp-play-log.txt", "rcp-play-log.head", "rcp-screens.json", "rcp-venues.json"];
        let sessions = ["sessions/my.rcp.json", "sessions/my.rcp.json.bak", "sessions/a.rcp.json.rcp.json"];
        for f in old.iter().chain(&sessions) {
            std::fs::write(d.join(f), *f).unwrap();
        }
        std::fs::write(d.join("media-index.json"), "other").unwrap();
        assert_eq!(move_rcp_files(&d).len(), 1);
        for f in old {
            assert_eq!(std::fs::read_to_string(d.join(f.replacen("rcp-", "ovcp-", 1))).unwrap(), f);
        }
        for f in ["sessions/my.ovcp.json", "sessions/my.ovcp.json.bak", "sessions/a.rcp.json.ovcp.json", "media-index.json"] {
            assert!(d.join(f).exists(), "{f}");
        }
        // once: never over the new ones
        std::fs::write(d.join("rcp-state.json"), "older").unwrap();
        assert!(move_rcp_files(&d).is_empty());
        assert_eq!(std::fs::read_to_string(d.join("ovcp-state.json")).unwrap(), "rcp-state.json");
        std::fs::remove_dir_all(d).unwrap();
    }
}
