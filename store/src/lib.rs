//! Keeping OV DJ's files safe on disk (#2): the OVCP server's ovcp-state.json and sessions.
//! - A file is written to its own temporary name, flushed to the disk, then renamed over the old one, and the
//!   folder is flushed too: after a crash or a power cut the file is the old one or the new one, never half.
//! - A file written with a backup keeps the previous version as `NAME.bak`.
//! - One writer per file: the latest snapshot wins, and an older one is never renamed over a newer one.
//! - A file that cannot be read is moved aside as `NAME.broken-TIME`, and the backup is used instead.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use serde::de::DeserializeOwned;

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
    write(path, bytes, backup, false)
}

/// As [`write_atomic`] with a backup, for a file only its owner may read (0600 on Unix): secrets such as tokens.
pub fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write(path, bytes, true, true)
}

fn write(path: &Path, bytes: &[u8], backup: bool, private: bool) -> std::io::Result<()> {
    static N: AtomicU64 = AtomicU64::new(0);
    let tmp = with_suffix(path, &format!(".tmp-{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    let res = (|| {
        let mut o = std::fs::OpenOptions::new();
        o.write(true).create(true).truncate(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            o.mode(0o600);
            let f = o.open(&tmp)?;
            // Also when a file of that name was left behind.
            f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        #[cfg(not(unix))]
        let _ = private;
        let mut f = o.open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        if backup {
            // For a moment only the backup exists; `load` falls back to it. No file yet (or another writer
            // moved it a moment ago) is fine.
            match rename(path, &backup_of(path)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        rename(&tmp, path)?;
        sync_dir(path);
        Ok(())
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

/// Windows refuses to rename a file, or over one, while another program has it open, as a virus scanner or the search
/// index does for a moment after each write: then again, for 2 s at most.
fn rename(from: &Path, to: &Path) -> std::io::Result<()> {
    let began = std::time::Instant::now();
    loop {
        match std::fs::rename(from, to) {
            Err(e) if cfg!(windows) && e.kind() == std::io::ErrorKind::PermissionDenied && began.elapsed().as_secs() < 2 => {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            r => return r,
        }
    }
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

/// The one writer of a file: `save` hands it the latest snapshot, and a thread of its own writes it when it can.
pub struct Saver {
    inner: Arc<Inner>,
}

struct Inner {
    path: PathBuf,
    /// The latest snapshot, its number, and whether the Saver is gone.
    latest: Mutex<(u64, String, bool)>,
    news: Condvar,
    /// The number of the snapshot last written; also keeps two writes from running at once.
    written: Mutex<u64>,
    report: Box<dyn Fn(String) + Send + Sync>,
}

impl Inner {
    fn write(&self, n: u64, json: &str) {
        let mut w = self.written.lock().unwrap_or_else(|p| p.into_inner());
        if n <= *w {
            return; // a newer one is on disk already
        }
        match write_atomic(&self.path, json.as_bytes(), true) {
            Ok(()) => *w = n,
            Err(e) => (self.report)(format!("cannot save {}: {e}", self.path.display())),
        }
    }
}

impl Saver {
    /// Start the writer thread. A failed write is told to `report`, in words for the operator.
    pub fn new(path: PathBuf, report: impl Fn(String) + Send + Sync + 'static) -> Saver {
        let inner = Arc::new(Inner {
            path,
            latest: Mutex::new((0, String::new(), false)),
            news: Condvar::new(),
            written: Mutex::new(0),
            report: Box::new(report),
        });
        let i = inner.clone();
        std::thread::Builder::new()
            .name("saver".into())
            .spawn(move || {
                let mut seen = 0;
                loop {
                    let (n, json) = {
                        let mut l = i.latest.lock().unwrap_or_else(|p| p.into_inner());
                        while l.0 == seen && !l.2 {
                            l = i.news.wait(l).unwrap_or_else(|p| p.into_inner());
                        }
                        if l.0 == seen {
                            return; // the Saver is gone and everything is written
                        }
                        (l.0, l.1.clone())
                    };
                    seen = n;
                    i.write(n, &json);
                }
            })
            .expect("a thread for the saver");
        Saver { inner }
    }

    pub fn save(&self, json: String) {
        let mut l = self.inner.latest.lock().unwrap_or_else(|p| p.into_inner());
        l.0 += 1;
        l.1 = json;
        self.inner.news.notify_one();
    }

    /// Write the latest snapshot now, if it is not on disk yet: before the program stops.
    pub fn flush(&self) {
        let (n, json) = {
            let l = self.inner.latest.lock().unwrap_or_else(|p| p.into_inner());
            (l.0, l.1.clone())
        };
        self.inner.write(n, &json);
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        self.inner.latest.lock().unwrap_or_else(|p| p.into_inner()).2 = true;
        self.inner.news.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir() -> PathBuf {
        // the time alone is the same for two tests that start together: Windows' clock is coarse
        static N: AtomicU64 = AtomicU64::new(0);
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let d = std::env::temp_dir().join(format!("ovdj-store-{}-{n}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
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
                        // Eight at a time, where the program has one writer for each file: on Windows one of them can be
                        // refused for longer than a write waits. It is told so, and tries again; no file may be bad for it.
                        let mut refused = 0;
                        while let Err(e) = write_atomic(&path, serde_json::to_string(&v).unwrap().as_bytes(), true) {
                            refused += 1;
                            assert!(cfg!(windows) && e.kind() == std::io::ErrorKind::PermissionDenied && refused < 10, "{e}");
                        }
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

    #[test]
    #[cfg(unix)]
    fn a_private_file_is_for_its_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let d = dir();
        let path = d.join("secrets.json");
        write_private(&path, b"1").unwrap();
        write_private(&path, b"2").unwrap();
        for p in [&path, &backup_of(&path)] {
            assert_eq!(std::fs::metadata(p).unwrap().permissions().mode() & 0o777, 0o600, "{}", p.display());
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "2");
    }

    #[test]
    fn the_saver_writes_the_latest() {
        let d = dir();
        let path = d.join("game.json");
        let s = Saver::new(path.clone(), |e| panic!("{e}"));
        for i in 0..100 {
            s.save(format!("[{i}]"));
        }
        s.flush();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[99]");
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "[99]", "an older snapshot never lands after a newer one");
        std::fs::remove_dir_all(d).unwrap();
    }

    #[test]
    fn a_failed_write_is_reported() {
        let d = dir();
        let (tx, rx) = std::sync::mpsc::channel();
        let tx = Mutex::new(tx);
        let s = Saver::new(d.join("no-such-folder/state.json"), move |e| tx.lock().unwrap().send(e).unwrap());
        s.save("[1]".into());
        let e = rx.recv_timeout(std::time::Duration::from_secs(5)).unwrap();
        assert!(e.contains("cannot save"), "{e}");
        std::fs::remove_dir_all(d).unwrap();
    }
}
