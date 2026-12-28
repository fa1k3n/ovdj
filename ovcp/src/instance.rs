//! An instance of a script as a session and a game type have it (#335): which script, on or off, and its parameters. Plain data: the
//! rules keep it, the automation runs it, and neither has to know the other (#560).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::line::{Addr, parse_addr};
use crate::words::good_name;

/// The most instances of a show, and the most scripts of a folder.
pub const MAX_INSTANCES: usize = 50;
pub const MAX_SCRIPTS: usize = 200;
/// The largest script, bytes.
pub const MAX_TEXT: usize = 64 * 1024;
/// An instance as it is saved.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    /// Its number, which the shortcuts that run it know it by (#351); a file from before has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<u32>,
    pub script: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(default = "yes", skip_serializing_if = "Clone::clone")]
    pub on: bool,
    #[serde(default)]
    pub params: Map<String, Value>,
}

fn yes() -> bool {
    true
}

impl Saved {
    /// From a file, which may have anything in it.
    pub fn read(v: &Value) -> Option<Saved> {
        let s: Saved = serde_json::from_value(v.clone()).ok()?;
        let flat = |v: &Value| !v.is_object() && !v.is_array() && v.as_str().is_none_or(|s| s.chars().count() <= 500) || players(v).is_some();
        let known = v.as_object()?.keys().all(|k| ["id", "script", "name", "on", "params"].contains(&k.as_str()));
        (known && good_id(&s.script) && s.name.as_deref().is_none_or(good_name) && s.params.len() <= 50 && s.params.values().all(flat)).then_some(s)
    }

    /// The songs of its players by the names their files have now (#383), as `now` tells them. False: nothing is new.
    pub(crate) fn follow<'a>(&mut self, now: impl Fn(&str) -> Option<&'a String>) -> bool {
        let mut any = false;
        for p in self.params.values_mut().filter(|v| players(v).is_some()).flat_map(|v| v.as_array_mut().expect("a list")) {
            if let Some(clip) = p["clip"].as_str().and_then(&now) {
                p["clip"] = clip.as_str().into();
                any = true;
            }
        }
        any
    }

    /// Lane `from` is lane `to` now.
    pub(crate) fn moved(&mut self, keys: &[String], from: Addr, to: Addr) -> bool {
        let mut any = false;
        for k in keys {
            if let Some(v) = self.params.get_mut(k).filter(|v| v.as_str().and_then(parse_addr) == Some(from)) {
                *v = to.to_string().into();
                any = true;
            }
        }
        any
    }
}

/// A team's players and their songs (#402), `[{"number":17,"clip":"goals/x"}]`: each number (0 to 99) once. Their names are never
/// saved (RP-50), so a list with anything more of a player in it is refused.
pub(crate) fn players(v: &Value) -> Option<BTreeMap<u64, &str>> {
    fn one(p: &Value) -> Option<(u64, &str)> {
        let only = p.as_object()?.len() == 2;
        let (number, clip) = (p["number"].as_u64()?, p["clip"].as_str()?);
        (only && number < 100 && !clip.is_empty() && clip.chars().count() <= 500).then_some((number, clip))
    }
    let list = v.as_array()?;
    let all: BTreeMap<u64, &str> = list.iter().map(one).collect::<Option<_>>()?;
    (all.len() == list.len()).then_some(all)
}

/// A script's ID, its file's name: 1 to 60 letters, digits, `-`, `_`, `.` or spaces.
pub(crate) fn good_id(id: &str) -> bool {
    (1..=60).contains(&id.chars().count())
        && id.trim() == id
        && !id.starts_with('.')
        && id.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' '))
}
