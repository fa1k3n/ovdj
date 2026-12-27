//! The scoreboard's edge (#533, `[gametime.gpio]`): reads whether the arena's game clock runs, from a contact on a GPIO of
//! this computer, and tells the hub when that changes. What it means for the game is the hub's.

use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::time::MissedTickBehavior;

use crate::handle::Shared;

/// How often the input is read. As music starts and stops by it, soon enough that nobody hears it.
const EVERY: Duration = Duration::from_millis(5);
/// One that cannot be read is tried again so often.
const AGAIN: Duration = Duration::from_secs(1);

pub struct Input {
    pub source: Source,
    /// So long a new level has to stay before it counts.
    pub debounce: Duration,
}

pub enum Source {
    /// A GPIO by its number; `low`: the clock runs while it is low.
    Pin { gpio: u32, low: bool },
    /// A file with `1` while the clock runs, else `0`.
    File(PathBuf),
}

/// Runs for ever.
pub async fn run(s: Shared, input: Input) {
    let mut every = tokio::time::interval(EVERY);
    every.set_missed_tick_behavior(MissedTickBehavior::Delay);
    let (mut line, mut steady) = (None, Steady::new(input.debounce.as_millis() as u64));
    let mut why = String::new();
    loop {
        every.tick().await;
        let read = match &input.source {
            Source::File(f) => file(f),
            Source::Pin { gpio, low } => pin(&mut line, *gpio, *low),
        };
        let level = read.as_ref().ok().copied();
        if let Some(now) = steady.read(level, s.now()) {
            match now {
                Some(true) => eprintln!("scoreboard: the clock runs"),
                Some(false) => eprintln!("scoreboard: the clock stands"),
                None => {}
            }
            s.act(|hub, at| hub.scoreboard(now, at)).await;
        }
        match read {
            Ok(_) => why.clear(),
            Err(e) => {
                // once for each fault
                if e != why {
                    eprintln!("scoreboard: the input cannot be read: {e}");
                    why = e;
                }
                tokio::time::sleep(AGAIN).await;
            }
        }
    }
}

fn file(f: &Path) -> Result<bool, String> {
    let text = std::fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?;
    match text.trim() {
        "1" => Ok(true),
        "0" => Ok(false),
        _ => Err(format!("{}: neither 1 nor 0", f.display())),
    }
}

#[cfg(target_os = "linux")]
type Line = gpiocdev::Request;
#[cfg(not(target_os = "linux"))]
type Line = ();

/// Asked for at the first read, and again after a fault. Its own resistor holds it at the level of a clock that stands, so that
/// a wire that comes loose stops the clock.
#[cfg(target_os = "linux")]
fn pin(line: &mut Option<Line>, gpio: u32, low: bool) -> Result<bool, String> {
    use gpiocdev::line::{Bias, Value};
    let said = |e: gpiocdev::Error| format!("GPIO{gpio}: {e}");
    if line.is_none() {
        let mut ask = gpiocdev::Request::builder();
        ask.with_consumer("ovdj scoreboard");
        // by its name, as a Pi's chips are not numbered alike in every kernel
        match gpiocdev::find_named_line(&format!("GPIO{gpio}")) {
            Some(found) => ask.with_found_line(&found),
            None => ask.on_chip("/dev/gpiochip0").with_line(gpio),
        };
        ask.as_input().with_bias(if low { Bias::PullUp } else { Bias::PullDown });
        *line = Some(ask.request().map_err(said)?);
    }
    let value = line.as_ref().expect("asked for above").lone_value();
    if value.is_err() {
        *line = None;
    }
    Ok((value.map_err(said)? == Value::Inactive) == low)
}

#[cfg(not(target_os = "linux"))]
fn pin(_: &mut Option<Line>, gpio: u32, _: bool) -> Result<bool, String> {
    Err(format!("GPIO{gpio}: only on Linux"))
}

/// A contact bounces: a level counts once it has stayed.
struct Steady {
    ms: u64,
    /// What was told last; None: nothing yet.
    told: Option<Option<bool>>,
    /// What is read, and since when.
    now: (Option<bool>, u64),
}

impl Steady {
    fn new(ms: u64) -> Steady {
        Steady { ms, told: None, now: (None, 0) }
    }

    /// What is news, if something is.
    fn read(&mut self, level: Option<bool>, at: u64) -> Option<Option<bool>> {
        if level != self.now.0 {
            self.now = (level, at);
        }
        if self.told == Some(level) || at.saturating_sub(self.now.1) < self.ms {
            return None;
        }
        self.told = Some(level);
        Some(level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: RP-210.
    #[test]
    fn a_contact_that_bounces_is_told_of_once() {
        let mut s = Steady::new(20);
        let mut said = Vec::new();
        // stands, then starts with three bounces, a spike, and stops
        for t in 0..400u64 {
            let level = matches!(t, 100..=103 | 107..=109 | 112..=299) || t == 50;
            said.extend(s.read(Some(level), t).map(|l| (t, l)));
        }
        assert_eq!(said, [(20, Some(false)), (132, Some(true)), (320, Some(false))]);
        assert_eq!((s.read(None, 400), s.read(None, 420), s.read(None, 440)), (None, Some(None), None), "a fault too");
    }

    /// Requirements: RP-210.
    #[test]
    fn a_file_says_1_or_0() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("clock");
        assert!(file(&f).is_err());
        for (text, is) in [("1\n", Ok(true)), ("0", Ok(false))] {
            std::fs::write(&f, text).unwrap();
            assert_eq!(file(&f), is);
        }
        std::fs::write(&f, "").unwrap();
        assert!(file(&f).unwrap_err().contains("neither"));
    }
}
