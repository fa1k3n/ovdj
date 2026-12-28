//! What the hub asks of those above it (#560), as traits of its own: the scripts behind [`Scripts`], which answer through [`Host`].
//! The hub calls these and never names who is behind them; the automation is put in at the start.

use std::collections::BTreeMap;

use ovdj_names::Message;
use serde_json::{Map, Value, json};

use crate::instance::Saved;
use crate::line::{Addr, Then};

/// The commands of scripts that led to something, the last one last: of which instance, and when. Empty for what comes from a
/// person, the clock, OVR or a song that ended by itself. What `ovdj.after` waited for has what led to the wait.
pub type Led = Vec<(u32, u64)>;

/// What the scripts reach of the engine: the hub, while they are being called.
pub trait Host {
    /// Does an OVCP command: what it answered, or the refusal's first line. What happens by it was led to by `led`.
    fn send(&mut self, line: &str, led: &Led) -> Result<String, String>;
    /// When the song of this lane ends, `then` takes over. False: another instance said so before.
    fn arm(&mut self, from: Addr, then: Then) -> Result<bool, String>;
    /// What holds now, as `ovdj.state()` gives it.
    fn state(&mut self) -> Value;
    /// The buses of the arena.
    fn buses(&self) -> Vec<u32>;
}

/// The scripts and their instances, as the hub has them. `now` is its clock, `at` the time of the day for the log.
pub trait Scripts: Send {
    /// One without scripts and instances, in their place while they are being called.
    fn stand_in(&self) -> Box<dyn Scripts>;
    /// Nothing is there that anything could happen to.
    fn is_empty(&self) -> bool;
    /// Every script there is, as the screens get it.
    fn scripts(&self) -> Vec<Value>;
    /// One of them, with its text.
    fn script(&self, id: &str) -> Option<Value>;
    /// The venue's own scripts as its folder has them now: ID and text. A shipped one's ID stays the shipped one's. Those
    /// instances whose script changed start again. False: nothing is new.
    fn own(&mut self, texts: &[(String, String)], host: &mut dyn Host, now: u64, at: &str) -> bool;
    /// The instances as they are saved. Not the plain hand-overs: the lanes say those (`then`), as before #335.
    fn saved(&self) -> Vec<Saved>;
    /// How many instances there are.
    fn count(&self) -> usize;
    /// The hand-overs of the lanes.
    fn hand_overs(&self) -> BTreeMap<Addr, Then>;
    /// The lane `from` is to hand over so (`LANE SET … THEN`, a file from before #335): its instance is changed, made or taken
    /// away. One of another script is only switched off.
    fn hand_over(&mut self, from: Addr, then: Option<Then>, host: &mut dyn Host, now: u64, at: &str);
    /// Lane `gone` was taken away: the plain hand-overs from and to it go too. Other instances wait for it to come back.
    fn lane_removed(&mut self, gone: Addr);
    /// Whether instances started or went since the last time.
    fn changed(&mut self) -> bool;
    /// The song of `lane` is about to end: what the scripts say now is done then.
    fn ending(&mut self, lane: Addr, body: &Value, host: &mut dyn Host, now: u64, at: &str);
    /// The song of `lane` ended and handed over, as an instance said.
    fn handed(&mut self, lane: Addr, at: &str);
    /// Another show's instances in place of these.
    fn replace(&mut self, list: &[Saved], host: &mut dyn Host, now: u64, at: &str);
    /// Files have other names now: the instances with their songs have them too.
    fn renamed(&mut self, renames: &[(String, String)], host: &mut dyn Host, now: u64, at: &str);
    /// Every instance, as the screens get them.
    fn json(&self) -> Value;
    /// The last `n` lines of the log, the oldest first.
    fn log(&self, n: usize) -> Vec<Entry>;
    /// The lines of the log since the last time.
    fn news(&mut self) -> Vec<Entry>;
    /// A new instance; gives its JSON.
    fn add(&mut self, is: Saved, host: &mut dyn Host, now: u64, at: &str) -> Result<Value, Refused>;
    /// Changes what is given: the parameters named (null: as the script has it), its name (`""`: none), on or off. One that was
    /// on starts again; ON also starts one that failed.
    #[allow(clippy::too_many_arguments)]
    fn set(
        &mut self,
        id: u32,
        name: Option<&str>,
        on: Option<bool>,
        params: Option<Map<String, Value>>,
        host: &mut dyn Host,
        now: u64,
        at: &str,
    ) -> Result<(), Refused>;
    /// A shortcut runs it: what it does then is for its script to say, with `ovdj.on("run", …)`.
    fn run(&mut self, id: u32, host: &mut dyn Host, now: u64, at: &str) -> Result<(), Refused>;
    fn remove(&mut self, id: u32) -> Result<(), Refused>;
    /// The lanes are others: an instance whose lane is gone is off until it is back.
    fn lanes_changed(&mut self, host: &mut dyn Host, now: u64, at: &str);
    /// Lane `from` is at `to` now: the instances follow it.
    fn lane_moved(&mut self, from: Addr, to: Addr, host: &mut dyn Host, now: u64, at: &str);
    /// Something happened, by the commands `led`: every instance that listens to it hears it, in their order.
    fn fire(&mut self, event: &str, body: &Value, led: Led, host: &mut dyn Host, now: u64, at: &str);
    /// The alerts there are now, the soonest over first: each by its ID, with when it goes (the hub's time) and whether that is
    /// counted down to. An ID is never used again.
    fn alerts(&self, now: u64) -> Vec<(String, u64, bool, Value)>;
    /// Whether an `ovdj.after` is over.
    fn due(&self, now: u64) -> bool;
    /// Calls what `ovdj.after` was given and is due, the earliest first. What those ask for waits for the next time.
    fn timers(&mut self, now: u64, host: &mut dyn Host, at: &str);
}

/// A refusal: the code, and why.
pub type Refused = (u16, Message);

/// What the hub tells the screens: a line of the log.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry(pub Map<String, Value>);

/// A transition as the scripts have it: its length in seconds.
pub fn in_seconds(mut t: Value) -> Value {
    if let Some(ms) = t.get("length").and_then(Value::as_f64) {
        t["length"] = json!(ms / 1000.0);
    }
    t
}
