//! Notices (#404): `[notice]` in default.toml names an address, an ntfy topic or a webhook, that is told in a line when something goes
//! wrong while nobody looks at the screen. It has the arena's name, the time and what happened, and never a song or a person.
//! The address is a secret of the arena's: it is never in the log.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime};

use ovdj_names::Message;
use serde_json::json;

use crate::handle::NoticeOut;

/// The same is not told again before this: an output that comes and goes is one notice.
const AGAIN: Duration = Duration::from_secs(600);
/// When the network is gone too: how long it waits before each new try.
const TRIES: [u64; 5] = [0, 5, 30, 120, 600];

static SWEDISH: LazyLock<BTreeMap<String, String>> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../clients/ovcp-web/lang/engine.sv.json")).expect("engine.sv.json"));

/// Who is told, and how (`[notice]`).
#[derive(Clone, Debug, Default)]
pub struct To {
    pub url: String,
    /// The arena's name, first in every notice.
    pub arena: Option<String>,
    /// In Swedish, not in English.
    pub swedish: bool,
    /// As an object with the words as `text`, for a webhook; else the words alone.
    pub json: bool,
}

/// What is sent for a notice at a time of the day (`2026-12-25T19:42:07+01:00`).
fn body(set: &To, n: &Message, time: &str) -> String {
    let words = if set.swedish { n.by(&SWEDISH) } else { n.by(&BTreeMap::new()) };
    let arena = set.arena.as_deref().unwrap_or("OV DJ");
    let text = format!("{arena} {}: {words}", time.get(11..16).unwrap_or(""));
    if set.json { json!({"text": text, "arena": arena, "what": n.id(), "time": time}).to_string() } else { text }
}

/// What tells: each notice is sent in the background, and tried again for a while. Needs the runtime.
pub fn start(set: To) -> NoticeOut {
    let client = reqwest::Client::builder().user_agent("OVDJ/0.1").timeout(Duration::from_secs(10)).build().expect("an HTTP client");
    let told: Mutex<HashMap<String, Instant>> = Mutex::default();
    let run = tokio::runtime::Handle::current();
    Arc::new(move |n: Message| {
        let time = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S%:z").to_string();
        let mut told = told.lock().unwrap_or_else(|p| p.into_inner());
        let what = n.by(&BTreeMap::new());
        if told.get(&what).is_some_and(|t| t.elapsed() < AGAIN) {
            return;
        }
        eprintln!("notice: {what}");
        told.insert(what, Instant::now());
        let kind = if set.json { "application/json" } else { "text/plain; charset=utf-8" };
        let post = client.post(&set.url).header("content-type", kind).body(body(&set, &n, &time));
        run.spawn(async move {
            for (i, wait) in TRIES.into_iter().enumerate() {
                tokio::time::sleep(Duration::from_secs(wait)).await;
                // none: the address is no address after all, and nothing would be sent
                let Some(post) = post.try_clone() else { return eprintln!("a notice was not sent: `url` under [notice] is no address") };
                match post.send().await.and_then(|r| r.error_for_status()) {
                    Ok(_) => return,
                    Err(e) => eprintln!("a notice was not taken ({} of {}): {}", i + 1, TRIES.len(), e.without_url()),
                }
            }
        });
    })
}

/// `DATA/running` is there while the server runs, and goes when it stops as it should. So one that is there at the start was left by a
/// crash or a power cut. It holds when that was last told: a server that crashes at every start tells of it once in ten minutes.
pub struct Mark(PathBuf);

impl Mark {
    /// The mark, and whether a crash is to be told of.
    pub fn new(data: &Path, now: SystemTime) -> (Mark, bool) {
        let file = data.join("running");
        let now = now.duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let left = std::fs::read_to_string(&file).ok();
        let last: u64 = left.as_deref().and_then(|t| t.trim().parse().ok()).unwrap_or(0);
        // a clock that was set back does not silence it
        let tell = left.is_some() && !(last..last + AGAIN.as_secs()).contains(&now);
        if let Err(e) = std::fs::write(&file, if tell { now } else { last }.to_string()) {
            eprintln!("{}: {e}; a crash will not be told of", file.display());
        }
        (Mark(file), tell)
    }

    /// The server stops as it should.
    pub fn stopped(self) {
        let _ = std::fs::remove_file(self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ovdj_names::msg;

    /// Requirements: RP-177.
    #[test]
    fn a_notice_has_the_arena_the_time_and_what_happened() {
        let time = "2026-12-25T19:42:07+01:00";
        let mut set = To { arena: Some("Ishallen".into()), ..To::default() };
        let n = msg!("notice.output", name = "Music");
        assert_eq!(body(&set, &n, time), "Ishallen 19:42: The sound output of Music is lost.");
        (set.swedish, set.json) = (true, true);
        let v: serde_json::Value = serde_json::from_str(&body(&set, &n, time)).unwrap();
        assert_eq!(
            v,
            json!({"text": "Ishallen 19:42: Ljudutgången för Music är borta.", "arena": "Ishallen", "what": "notice.output", "time": time})
        );
    }

    /// Requirements: RP-177.
    #[test]
    fn only_a_server_that_did_not_stop_as_it_should_tells_of_a_crash() {
        let dir = tempfile::tempdir().unwrap();
        let at = |s: u64| Mark::new(dir.path(), SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000 + s));
        let (m, crashed) = at(0);
        assert!(!crashed, "the first start");
        m.stopped();
        assert!(!at(10).1, "it was stopped");
        assert!(at(20).1, "left running");
        assert!(!at(25).1 && !at(500).1, "it crashes at every start: told once");
        assert!(at(700).1);
    }
}
