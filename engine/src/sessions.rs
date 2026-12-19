//! Saved sessions: one JSON file each in DATA/sessions (SE-14).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::game::Game;

#[derive(Serialize, Deserialize)]
struct File {
    name: String,
    /// Seconds since 1970.
    saved: u64,
    game: Game,
}

/// What the list of sessions shows (SE-08).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Info {
    pub name: String,
    pub saved: u64,
    pub home: String,
    pub away: String,
    pub tracks: usize,
}

pub struct Store {
    dir: PathBuf,
}

/// A file name from a session name: letters and digits, the rest as dashes.
fn file_name(name: &str) -> String {
    let mut s: String = name.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    while s.contains("--") {
        s = s.replace("--", "-");
    }
    format!("{}.json", s.trim_matches('-'))
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// SE-13: 1 to 60 characters, trimmed.
pub fn check_name(name: &str) -> Result<String, String> {
    let n = name.trim();
    let len = n.chars().count();
    if len == 0 || len > 60 || file_name(n) == ".json" {
        return Err("A session name is 1 to 60 characters, with a letter or digit".into());
    }
    Ok(n.to_string())
}

impl Store {
    pub fn new(data: &Path) -> std::io::Result<Store> {
        let dir = data.join("sessions");
        std::fs::create_dir_all(&dir)?;
        Ok(Store { dir })
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(file_name(name))
    }

    /// The saved sessions, newest first.
    pub fn list(&self) -> Vec<Info> {
        let mut out: Vec<Info> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| {
                let f: File = serde_json::from_str(&std::fs::read_to_string(e.path()).ok()?)
                    .map_err(|err| tracing::warn!("skipping {}: {err}", e.path().display()))
                    .ok()?;
                Some(Info {
                    name: f.name,
                    saved: f.saved,
                    home: f.game.teams.home.name.clone(),
                    away: f.game.teams.away.name.clone(),
                    tracks: f.game.slots.iter().map(|s| s.tracks.len()).sum::<usize>() + f.game.queue.len(),
                })
            })
            .collect();
        out.sort_by(|a, b| b.saved.cmp(&a.saved).then(a.name.cmp(&b.name)));
        out
    }

    /// Whether saving under `name` would overwrite another session than `current`.
    pub fn taken(&self, name: &str, current: Option<&str>) -> bool {
        self.path(name).exists() && current.map(|c| file_name(c) != file_name(name)).unwrap_or(true)
    }

    pub fn save(&self, name: &str, game: &Game) -> std::io::Result<()> {
        let f = File { name: name.to_string(), saved: now(), game: game.clone() };
        let path = self.path(name);
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(&f)?)?;
        std::fs::rename(&tmp, &path)
    }

    pub fn load(&self, name: &str) -> Result<Game, String> {
        let s = std::fs::read_to_string(self.path(name)).map_err(|_| format!("No session called {name}"))?;
        let f: File = serde_json::from_str(&s).map_err(|e| format!("{name} cannot be read: {e}"))?;
        Ok(f.game)
    }

    pub fn delete(&self, name: &str) -> Result<(), String> {
        std::fs::remove_file(self.path(name)).map_err(|_| format!("No session called {name}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;
    use crate::game::Command;

    fn store() -> (Store, PathBuf) {
        let dir = std::env::temp_dir().join(format!("rinkdj-test-{}-{}", std::process::id(), now() as u128 * 1000 + rand_ish()));
        (Store::new(&dir).unwrap(), dir)
    }
    fn rand_ish() -> u128 {
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().subsec_nanos() as u128
    }

    #[test]
    fn a_session_saves_and_loads_back_whole() {
        let (s, dir) = store();
        let mut g = demo::game(None);
        g.apply(Command::NudgeStart { slot: "home".into(), i: 0, delta: 1.5 }).unwrap();
        s.save("Norrby A-team", &g).unwrap();
        let back = s.load("Norrby A-team").unwrap();
        assert_eq!(back.slots, g.slots);
        assert_eq!(back.queue, g.queue);
        assert_eq!(back.teams, g.teams);
        assert_eq!(back.score, g.score);
        let list = s.list();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "Norrby A-team");
        assert_eq!(list[0].home, "Norrby Lynx");
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn names_are_checked_and_overwrites_are_noticed() {
        let (s, dir) = store();
        assert!(check_name("  ").is_err());
        assert!(check_name(&"x".repeat(61)).is_err());
        assert!(check_name("---").is_err());
        assert_eq!(check_name("  U16 <b>Lynx</b> ").unwrap(), "U16 <b>Lynx</b>");
        let g = demo::game(None);
        s.save("U16", &g).unwrap();
        assert!(s.taken("u16", None));
        assert!(!s.taken("U16", Some("U16")));
        assert!(s.taken("U16", Some("A-team")));
        s.delete("U16").unwrap();
        assert!(s.list().is_empty());
        std::fs::remove_dir_all(dir).ok();
    }

    #[test]
    fn a_session_from_an_earlier_engine_loads() {
        // no teams, session or dirty fields: they were added later (SE-15)
        let mut v = serde_json::to_value(demo::game(None)).unwrap();
        for k in ["teams", "session", "dirty", "auto", "clockRun"] {
            v.as_object_mut().unwrap().remove(k);
        }
        let g: Game = serde_json::from_value(v).unwrap();
        assert_eq!(g.teams.home.short, "HOM");
        assert!(g.auto);
    }
}
