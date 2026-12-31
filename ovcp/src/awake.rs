//! The computer stays awake while a song plays or a game is on (#767): music alone keeps no computer from sleeping, and an engine that
//! is run from a phone has nobody at its keys. The display is the desk's own matter.
//!
//! On Linux `systemd-inhibit` holds the lock for as long as its input is open, so it goes with the engine however that ends. On Windows
//! the lock is the thread's that asked. Where the system refuses, the log says so once, and the music plays all the same.

use crate::handle::Shared;
use std::time::Duration;

/// How often it is looked at.
const LOOK: Duration = Duration::from_secs(5);
/// So long after the last song, or the game, it is let go: a pause is not the end, and a computer whose time without a key press
/// has run out goes to sleep the moment it may.
const AFTER: u64 = 30 * 60_000;

/// Whether to hold, by when it was needed last.
#[derive(Default)]
struct Need(Option<u64>);

impl Need {
    fn holds(&mut self, needed: bool, now: u64) -> bool {
        if needed {
            self.0 = Some(now);
        }
        self.0.is_some_and(|at| now.saturating_sub(at) < AFTER)
    }
}

/// Look from now on. It ends with the program. A box never goes to sleep by itself, and is not looked at.
pub fn attach(s: &Shared) {
    if s.kit.get().is_some() {
        return;
    }
    let s = s.clone();
    let (tell, told) = std::sync::mpsc::channel::<bool>();
    // a thread of its own: on Windows the lock is this thread's, and on Linux a program is waited for
    std::thread::spawn(move || {
        let mut lock = Lock::default();
        while let Ok(on) = told.recv() {
            lock.set(on);
        }
    });
    tokio::spawn(async move {
        let mut every = tokio::time::interval(LOOK);
        every.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        let (mut need, mut held) = (Need::default(), false);
        loop {
            every.tick().await;
            let mut on = false;
            s.act(|hub, now| {
                on = need.holds(hub.awake(now), now);
                Default::default()
            })
            .await;
            if on != held {
                held = on;
                if tell.send(on).is_err() {
                    return;
                }
            }
        }
    });
}

fn refused(why: &str) {
    eprintln!("this computer may go to sleep while music plays: {why}");
}

#[cfg(unix)]
#[derive(Default)]
struct Lock {
    child: Option<std::process::Child>,
    said: bool,
}

#[cfg(unix)]
impl Lock {
    fn set(&mut self, on: bool) {
        if let Some(mut c) = self.child.take() {
            drop(c.stdin.take()); // its end
            let _ = c.wait();
        }
        if !on {
            return;
        }
        match hold("systemd-inhibit") {
            Ok(c) => self.child = Some(c),
            Err(why) if !self.said => {
                self.said = true;
                refused(&why);
            }
            Err(_) => {}
        }
    }
}

/// The program that holds the lock, once it does: what it runs says so.
#[cfg(unix)]
fn hold(program: &str) -> Result<std::process::Child, String> {
    use std::io::{BufRead, BufReader, Read};
    use std::process::{Command, Stdio};
    let who = format!("--who={}", ovdj_names::PRODUCT);
    let mut c = Command::new(program)
        .args(["--what=sleep:idle", "--mode=block", &who, "--why=Music or a game", "sh", "-c", "echo held; exec cat >/dev/null"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{program}: {e}"))?;
    let mut said = String::new();
    if let Some(out) = c.stdout.take() {
        let _ = BufReader::new(out).read_line(&mut said);
    }
    if said.trim() == "held" {
        return Ok(c);
    }
    let mut why = String::new();
    if let Some(mut e) = c.stderr.take() {
        let _ = e.read_to_string(&mut why);
    }
    let _ = c.wait();
    Err(why.lines().next().unwrap_or("it was refused").to_string())
}

#[cfg(windows)]
#[derive(Default)]
struct Lock {
    said: bool,
}

#[cfg(windows)]
impl Lock {
    fn set(&mut self, on: bool) {
        use windows_sys::Win32::System::Power::{ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState};
        // SAFETY: it takes flags only, and no memory of ours.
        let was = unsafe { SetThreadExecutionState(if on { ES_CONTINUOUS | ES_SYSTEM_REQUIRED } else { ES_CONTINUOUS }) };
        if was == 0 && !std::mem::replace(&mut self.said, true) {
            refused("Windows refused it");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: RP-237.
    #[test]
    fn it_is_held_through_a_pause_and_let_go_after() {
        let mut n = Need::default();
        assert!(!n.holds(false, 0));
        assert!(n.holds(true, 1_000));
        assert!(n.holds(false, 1_000 + AFTER - 1));
        assert!(!n.holds(false, 1_000 + AFTER));
        assert!(n.holds(true, 2_000 + AFTER));
    }

    /// Requirements: RP-237.
    #[cfg(unix)]
    #[test]
    fn a_lock_lasts_as_long_as_its_input_and_a_refusal_says_why() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().unwrap();
        let program = |name: &str, text: &str| {
            let at = dir.path().join(name);
            std::fs::write(&at, text).unwrap();
            std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755)).unwrap();
            at.to_str().unwrap().to_string()
        };
        // as systemd-inhibit: what comes after its options is run
        let mut c = hold(&program("yes", "#!/bin/sh\nwhile [ \"${1#--}\" != \"$1\" ]; do shift; done\nexec \"$@\"\n")).unwrap();
        assert!(c.try_wait().unwrap().is_none());
        drop(c.stdin.take());
        assert!(c.wait().unwrap().success());
        let no = program("no", "#!/bin/sh\necho 'Failed to inhibit: Access denied' >&2\nexit 1\n");
        assert_eq!(hold(&no).unwrap_err(), "Failed to inhibit: Access denied");
        assert!(hold("/nowhere/systemd-inhibit").is_err());
    }
}
