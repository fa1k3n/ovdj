//! Keeping game.json and the sessions safe on disk (#2).
//! - A file is written to its own temporary name, flushed to the disk, then renamed over the old one, and the
//!   folder is flushed too: after a crash or a power cut the file is the old one or the new one, never half.
//! - game.json keeps the previous version as game.json.bak.
//! - One writer per file: the latest snapshot wins, and an older one is never renamed over a newer one.
//! - A file that cannot be read is moved aside as `NAME.broken-TIME`, and the backup is used instead.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::de::DeserializeOwned;
use tokio::sync::watch;

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut s = path.as_os_str().to_owned();
    s.push(suffix);
    PathBuf::from(s)
}

pub fn backup_of(path: &Path) -> PathBuf {
    with_suffix(path, ".bak")
}

/// Write `bytes` to `path` so that the file is always whole. With `backup`, the old file becomes `path.bak`.
pub fn write_atomic(path: &Path, bytes: &[u8], backup: bool) -> std::io::Result<()> {
    static N: AtomicU64 = AtomicU64::new(0);
    let tmp = with_suffix(path, &format!(".tmp-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let res = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        if backup {
            // For a moment only the backup exists; `load` falls back to it. No file yet (or another writer
            // moved it a moment ago) is fine.
            match std::fs::rename(path, backup_of(path)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        std::fs::rename(&tmp, path)?;
        sync_dir(path);
        Ok(())
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

fn sync_dir(path: &Path) {
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        if let Ok(d) = std::fs::File::open(if dir.as_os_str().is_empty() { Path::new(".") } else { dir }) {
            let _ = d.sync_all();
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

/// What reading a saved file gave.
#[derive(Debug)]
pub enum Loaded<T> {
    /// There is no file (nor backup): a first start.
    Missing,
    Ok(T),
    /// The file was missing or broken; this is the backup. The text says what happened, for the operator.
    Recovered(T, String),
    /// Neither the file nor its backup could be read.
    Broken(String),
}

/// Read a file written by `write_atomic`, falling back to its backup.
pub fn load<T: DeserializeOwned>(path: &Path) -> Loaded<T> {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let bak = backup_of(path);
    let from_backup = |why: String| -> Loaded<T> {
        match std::fs::read_to_string(&bak).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str(&s).map_err(|e| e.to_string())) {
            Ok(v) => Loaded::Recovered(v, format!("{why}; started from the backup of the last save but one")),
            Err(e) if bak.exists() => Loaded::Broken(format!("{why}, and the backup cannot be read either ({e})")),
            Err(_) => Loaded::Broken(why),
        }
    };
    match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if bak.exists() {
                from_backup(format!("{name} was missing"))
            } else {
                Loaded::Missing
            }
        }
        Err(e) => from_backup(format!("{name} cannot be read ({e})")),
        Ok(s) => match serde_json::from_str(&s) {
            Ok(v) => Loaded::Ok(v),
            Err(e) => {
                let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                let aside = with_suffix(path, &format!(".broken-{secs}"));
                let kept = match std::fs::rename(path, &aside) {
                    Ok(()) => format!(", kept as {}", aside.file_name().unwrap_or_default().to_string_lossy()),
                    Err(_) => String::new(),
                };
                from_backup(format!("{name} was damaged ({e}){kept}"))
            }
        },
    }
}

/// The one writer of a file: `save` hands it the latest snapshot, and a task writes it when it can.
pub struct Saver {
    tx: watch::Sender<(u64, String)>,
    inner: Arc<Inner>,
}

struct Inner {
    path: PathBuf,
    /// The number of the snapshot last written; also keeps two writes from running at once.
    written: Mutex<u64>,
}

impl Inner {
    fn write(&self, n: u64, json: &str) {
        let mut w = self.written.lock().unwrap_or_else(|p| p.into_inner());
        if n <= *w {
            return; // a newer one is on disk already
        }
        match write_atomic(&self.path, json.as_bytes(), true) {
            Ok(()) => *w = n,
            Err(e) => tracing::warn!("cannot save {}: {e}", self.path.display()),
        }
    }
}

impl Saver {
    /// Start the writer task (needs a tokio runtime).
    pub fn new(path: PathBuf) -> Saver {
        let (tx, mut rx) = watch::channel((0u64, String::new()));
        let inner = Arc::new(Inner { path, written: Mutex::new(0) });
        let i = inner.clone();
        tokio::spawn(async move {
            while rx.changed().await.is_ok() {
                let (n, json) = rx.borrow_and_update().clone();
                let i = i.clone();
                let _ = tokio::task::spawn_blocking(move || i.write(n, &json)).await;
            }
        });
        Saver { tx, inner }
    }

    pub fn save(&self, json: String) {
        self.tx.send_modify(|(n, j)| {
            *n += 1;
            *j = json;
        });
    }

    /// Write the latest snapshot now, if it is not on disk yet: before the engine stops.
    pub fn flush(&self) {
        let (n, json) = self.tx.borrow().clone();
        self.inner.write(n, &json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> PathBuf {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("rinkdj-save-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn concurrent_writes_never_leave_a_bad_file() {
        let d = dir();
        let path = d.join("game.json");
        write_atomic(&path, b"[0]", true).unwrap();
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let reader = {
            let (path, stop) = (path.clone(), stop.clone());
            std::thread::spawn(move || {
                let mut reads = 0;
                while !stop.load(Ordering::Relaxed) {
                    // The file can be missing for a moment while the backup is made; never half written.
                    if let Ok(s) = std::fs::read_to_string(&path) {
                        let v: Vec<u64> = serde_json::from_str(&s).unwrap_or_else(|e| panic!("bad file {s:?}: {e}"));
                        assert_eq!(v.len(), 1 + v[0] as usize % 500);
                        reads += 1;
                    }
                }
                reads
            })
        };
        let writers: Vec<_> = (0..8u64)
            .map(|t| {
                let path = path.clone();
                std::thread::spawn(move || {
                    for i in 0..40u64 {
                        let k = t * 1000 + i;
                        let v: Vec<u64> = std::iter::once(k).chain(std::iter::repeat_n(7, k as usize % 500)).collect();
                        write_atomic(&path, serde_json::to_string(&v).unwrap().as_bytes(), true).unwrap();
                    }
                })
            })
            .collect();
        for w in writers {
            w.join().unwrap();
        }
        stop.store(true, Ordering::Relaxed);
        assert!(reader.join().unwrap() > 0);
        assert!(matches!(load::<Vec<u64>>(&path), Loaded::Ok(_)));
        let left: Vec<_> =
            std::fs::read_dir(&d).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).filter(|n| n.contains(".tmp-")).collect();
        assert!(left.is_empty(), "temporary files left: {left:?}");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_damaged_file_is_kept_aside_and_the_backup_used() {
        let d = dir();
        let path = d.join("game.json");
        assert!(matches!(load::<Vec<u32>>(&path), Loaded::Missing));
        write_atomic(&path, b"[1]", true).unwrap();
        write_atomic(&path, b"[2]", true).unwrap();
        std::fs::write(&path, b"[2, 3").unwrap(); // cut off, as by a power cut before this change
        match load::<Vec<u32>>(&path) {
            Loaded::Recovered(v, why) => {
                assert_eq!(v, [1]);
                assert!(why.contains("damaged") && why.contains("broken-"), "{why}");
            }
            other => panic!("{other:?}"),
        }
        assert!(std::fs::read_dir(&d).unwrap().any(|e| e.unwrap().file_name().to_string_lossy().starts_with("game.json.broken-")));
        // Both gone bad: nothing to start from.
        std::fs::write(&path, b"{").unwrap();
        std::fs::write(backup_of(&path), b"{").unwrap();
        assert!(matches!(load::<Vec<u32>>(&path), Loaded::Broken(_)));
        std::fs::remove_dir_all(d).unwrap();
    }

    #[tokio::test]
    async fn the_saver_writes_the_latest() {
        let d = dir();
        let path = d.join("game.json");
        let s = Saver::new(path.clone());
        for i in 0..100 {
            s.save(format!("[{i}]"));
        }
        s.flush();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[99]");
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[99]", "an older snapshot never lands after a newer one");
        std::fs::remove_dir_all(d).unwrap();
    }
}
