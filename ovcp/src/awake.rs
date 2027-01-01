//! The computer stays awake while a song plays or a game is on (#767): music alone keeps no computer from sleeping, and an engine that
//! is run from a phone has nobody at its keys. The display is the desk's own matter.
//!
//! On Linux `systemd-inhibit` holds the lock for as long as its input is open, so it goes with the engine however that ends. On Windows
//! the lock is the thread's that asked. A lock that is lost is taken again. Where the system refuses, the log says so once, and the music plays all the same.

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
        let mut need = Need::default();
        loop {
            every.tick().await;
            let mut on = false;
            s.act(|hub, now| {
                on = need.holds(hub.awake(now), now);
                Default::default()
            })
            .await;
            if tell.send(on).is_err() {
                return;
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
    on: bool,
    child: Option<std::process::Child>,
    said: bool,
}

#[cfg(unix)]
impl Lock {
    fn set(&mut self, on: bool) {
        self.set_by("systemd-inhibit", on);
    }

    /// Told at every look. A refusal is not asked about again until the next time it is needed; a lock whose program has ended is.
    fn set_by(&mut self, program: &str, on: bool) {
        let lost = self.child.as_mut().is_some_and(|c| !matches!(c.try_wait(), Ok(None)));
        if on == self.on && !lost {
            return;
        }
        self.on = on;
        if let Some(mut c) = self.child.take() {
            drop(c.stdin.take()); // its end
            let _ = c.wait();
        }
        if !on {
            return;
        }
        // without a login at the screen sleep may be refused where idle is not, and idle alone is better than nothing
        self.child = hold(program, "sleep:idle")
            .or_else(|why| {
                if !std::mem::replace(&mut self.said, true) {
                    refused(&why);
                }
                hold(program, "idle")
            })
            .ok();
    }
}

/// The program that holds the lock, once it does: what it runs says so.
#[cfg(unix)]
fn hold(program: &str, what: &str) -> Result<std::process::Child, String> {
    use std::io::{BufRead, BufReader, Read};
    use std::process::{Command, Stdio};
    let who = format!("--who={}", ovdj_names::PRODUCT);
    let what = format!("--what={what}");
    let mut ask = Command::new(program);
    // SAFETY: setsid only, which may be called between fork and exec, and touches no memory.
    #[cfg(target_os = "linux")]
    unsafe {
        use std::os::unix::process::CommandExt;
        // no terminal of its own: started over SSH it would ask for a password there, and hold nothing until it was answered
        ask.pre_exec(|| if libc::setsid() < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) });
    }
    let mut c = ask
        .args([&what, "--mode=block", &who, "--why=Music or a game", "sh", "-c", "echo held; exec cat >/dev/null"])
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
    on: bool,
    said: bool,
}

#[cfg(windows)]
impl Lock {
    fn set(&mut self, on: bool) {
        if std::mem::replace(&mut self.on, on) == on {
            return;
        }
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

    /// A small program to start. A shell writes it, and not this process (#848): what another test starts just then would have the file
    /// open for writing too, and Linux does not run such a file.
    #[cfg(unix)]
    fn program(dir: &std::path::Path, name: &str, text: &str) -> String {
        let at = dir.join(name).to_str().unwrap().to_string();
        let write = "printf '#!/bin/sh\\n%s' \"$2\" > \"$1\" && chmod 755 \"$1\"";
        assert!(std::process::Command::new("sh").args(["-c", write, "sh", &at, text]).status().unwrap().success());
        at
    }

    /// As systemd-inhibit: what comes after its options is run.
    #[cfg(unix)]
    const RUNS: &str = "while [ \"${1#--}\" != \"$1\" ]; do shift; done\nexec \"$@\"\n";

    /// Requirements: RP-237.
    #[cfg(unix)]
    #[test]
    fn a_lock_lasts_as_long_as_its_input_and_a_refusal_says_why() {
        let dir = tempfile::tempdir().unwrap();
        let mut c = hold(&program(dir.path(), "yes", RUNS), "sleep:idle").unwrap();
        assert!(c.try_wait().unwrap().is_none());
        drop(c.stdin.take());
        assert!(c.wait().unwrap().success());
        let no = program(dir.path(), "no", "echo 'Failed to inhibit: Access denied' >&2\nexit 1\n");
        assert_eq!(hold(&no, "idle").unwrap_err(), "Failed to inhibit: Access denied");
        assert!(hold("/nowhere/systemd-inhibit", "idle").is_err());
    }

    /// Requirements: RP-237.
    #[cfg(target_os = "linux")]
    #[test]
    fn it_has_no_terminal_to_ask_for_a_password_in() {
        let dir = tempfile::tempdir().unwrap();
        // its session is its own, so no terminal is
        let yes = program(dir.path(), "yes", &format!("[ \"$(cut -d' ' -f6 /proc/$$/stat)\" = $$ ] || exit 1\n{RUNS}"));
        let mut c = hold(&yes, "idle").unwrap();
        drop(c.stdin.take());
        c.wait().unwrap();
    }

    /// Requirements: RP-237.
    #[cfg(unix)]
    #[test]
    fn a_lost_lock_is_taken_again_and_idle_alone_where_sleep_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let log = dir.path().join("log");
        let asked = || std::fs::read_to_string(&log).unwrap().lines().map(str::to_string).collect::<Vec<_>>();
        let partly = program(
            dir.path(),
            "partly",
            &format!("echo \"$1\" >> '{}'\n[ \"$1\" = --what=idle ] || {{ echo no >&2; exit 1; }}\n{RUNS}", log.display()),
        );
        let mut l = Lock::default();
        l.set_by(&partly, true);
        l.set_by(&partly, true);
        assert!(l.said && l.child.is_some());
        assert_eq!(asked(), ["--what=sleep:idle", "--what=idle"]);
        let c = l.child.as_mut().unwrap();
        c.kill().unwrap();
        c.wait().unwrap();
        l.set_by(&partly, true);
        assert!(l.child.as_mut().unwrap().try_wait().unwrap().is_none());
        assert_eq!(asked().len(), 4);
        l.set_by(&partly, false);
        assert!(l.child.is_none());
        // refused altogether: not asked at every look
        let no = program(dir.path(), "no", &format!("echo \"$1\" >> '{}'\nexit 1\n", log.display()));
        l.set_by(&no, true);
        l.set_by(&no, true);
        assert_eq!(asked().len(), 6);
    }
}
