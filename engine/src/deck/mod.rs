//! The Stream Deck XL (requirements/04-sd-stream-deck.md). The deck is one more controller: the engine works out
//! its 32 keys from the game (layout), sends them to every client for their Deck views, and to the device thread,
//! which draws them (render) and sends key presses back (device).

#[cfg(feature = "deck")]
pub mod device;
pub mod layout;
#[cfg(feature = "deck")]
pub mod render;

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::watch;

use crate::game::{Command, Game};
pub use layout::{Action, KeyFace};

/// How long New game must be held (SD-06).
pub const HOLD: Duration = Duration::from_secs(2);
pub const SKINS: [&str; 3] = ["lcars", "solarized-dark", "solarized-light"];

fn yes() -> bool {
    true
}

/// Commands about the deck (`deck_…` in the protocol).
#[derive(Deserialize, Debug, PartialEq)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum DeckCmd {
    /// A key of the deck, or of a client's Deck view, goes down (or up, with `down: false`).
    DeckPress {
        key: usize,
        #[serde(default = "yes")]
        down: bool,
    },
    /// The deck's brightness, 0–100.
    DeckBrightness { value: u8 },
    /// The skin the deck is drawn in.
    DeckSkin { skin: String },
}

/// What the device thread shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub keys: Vec<KeyFace>,
    pub skin: String,
    pub brightness: u8,
}

/// From the device thread.
#[cfg(feature = "deck")]
#[derive(Debug)]
pub enum Event {
    Connected(bool),
    Key { key: usize, down: bool },
}

/// What a key press comes to.
#[derive(Debug, PartialEq)]
pub enum Press {
    Do(Command),
    Toast(String),
    Nothing,
}

/// Kept in deck.json beside game.json.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Settings {
    skin: String,
    brightness: u8,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { skin: "lcars".into(), brightness: 70 }
    }
}

struct St {
    keys: Vec<KeyFace>,
    connected: bool,
    set: Settings,
    /// A hold key that is down, and since when.
    held: Option<(usize, Instant)>,
}

pub struct Deck {
    st: Mutex<St>,
    frames: watch::Sender<Frame>,
    file: Option<PathBuf>,
}

impl Deck {
    /// The deck's state, with its settings from `file` when there is one.
    pub fn new(g: &Game, file: Option<PathBuf>) -> Deck {
        let set: Settings = file
            .as_ref()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .and_then(|s| serde_json::from_str(&s).ok())
            .filter(|s: &Settings| SKINS.contains(&s.skin.as_str()))
            .unwrap_or_default();
        let keys = layout::faces(g);
        let (frames, _) = watch::channel(Frame { keys: keys.clone(), skin: set.skin.clone(), brightness: set.brightness });
        Deck { st: Mutex::new(St { keys, connected: false, set, held: None }), frames, file }
    }

    /// For the device thread.
    #[cfg_attr(not(feature = "deck"), allow(dead_code))]
    pub fn frames(&self) -> watch::Receiver<Frame> {
        self.frames.subscribe()
    }

    fn msg_of(st: &St) -> String {
        json!({"type": "deck", "connected": st.connected, "skin": st.set.skin, "brightness": st.set.brightness, "keys": st.keys}).to_string()
    }

    /// The `deck` message for clients.
    pub fn msg(&self) -> String {
        Self::msg_of(&self.st.lock().unwrap())
    }

    fn changed(&self, st: &St) -> String {
        self.frames.send_replace(Frame { keys: st.keys.clone(), skin: st.set.skin.clone(), brightness: st.set.brightness });
        Self::msg_of(st)
    }

    /// Bring the keys up to date with the game. Returns the `deck` message when they changed (SD-05).
    pub fn sync(&self, g: &Game) -> Option<String> {
        let keys = layout::faces(g);
        let mut st = self.st.lock().unwrap();
        if st.keys == keys {
            return None;
        }
        st.keys = keys;
        Some(self.changed(&st))
    }

    /// The device came or went (SD-01, SD-02).
    #[cfg_attr(not(feature = "deck"), allow(dead_code))]
    pub fn set_connected(&self, on: bool) -> Option<String> {
        let mut st = self.st.lock().unwrap();
        if st.connected == on {
            return None;
        }
        st.connected = on;
        st.held = None;
        Some(Self::msg_of(&st))
    }

    /// A key goes down or up. Most keys act when they go down; New game only once held for `HOLD` (see `hold_due`).
    pub fn press(&self, g: &Game, key: usize, down: bool) -> Press {
        let mut st = self.st.lock().unwrap();
        match layout::action(g, key) {
            Some(Action::Now(c)) if down => Press::Do(c),
            Some(Action::Hold(_)) if down => {
                st.held = Some((key, Instant::now()));
                Press::Nothing
            }
            Some(Action::Hold(_)) => match st.held.take() {
                Some((k, _)) if k == key => Press::Toast(format!("Hold {} for {} seconds", st.keys[key].label, HOLD.as_secs())),
                other => {
                    st.held = other;
                    Press::Nothing
                }
            },
            _ => Press::Nothing,
        }
    }

    /// The command of a hold key that has now been down long enough.
    pub fn hold_due(&self, g: &Game) -> Option<Command> {
        let mut st = self.st.lock().unwrap();
        let (key, since) = st.held?;
        if since.elapsed() < HOLD {
            return None;
        }
        st.held = None;
        match layout::action(g, key) {
            Some(Action::Hold(c)) => Some(c),
            _ => None,
        }
    }

    fn save(&self, set: &Settings) {
        if let Some(f) = &self.file {
            if let Err(e) = serde_json::to_string_pretty(set).map_err(std::io::Error::other).and_then(|j| std::fs::write(f, j)) {
                tracing::warn!("cannot save {}: {e}", f.display());
            }
        }
    }

    /// The deck's skin (SD-07). Returns the `deck` message.
    pub fn set_skin(&self, skin: &str) -> Result<String, String> {
        if !SKINS.contains(&skin) {
            return Err(format!("no skin {skin}; there are {}", SKINS.join(", ")));
        }
        let mut st = self.st.lock().unwrap();
        st.set.skin = skin.to_string();
        self.save(&st.set);
        Ok(self.changed(&st))
    }

    /// The deck's brightness, 0–100 (SD-07). Returns the `deck` message.
    pub fn set_brightness(&self, value: u8) -> String {
        let mut st = self.st.lock().unwrap();
        st.set.brightness = value.min(100);
        self.save(&st.set);
        self.changed(&st)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;

    #[test]
    fn deck_commands_parse() {
        let p = |s: &str| serde_json::from_str::<DeckCmd>(s).unwrap();
        assert_eq!(p(r#"{"cmd":"deck_press","key":3}"#), DeckCmd::DeckPress { key: 3, down: true });
        assert_eq!(p(r#"{"cmd":"deck_press","key":23,"down":false}"#), DeckCmd::DeckPress { key: 23, down: false });
        assert_eq!(p(r#"{"cmd":"deck_brightness","value":40}"#), DeckCmd::DeckBrightness { value: 40 });
        assert_eq!(p(r#"{"cmd":"deck_skin","skin":"solarized-light"}"#), DeckCmd::DeckSkin { skin: "solarized-light".into() });
    }

    /// SD-05: the keys change when the game does, and only then.
    #[test]
    fn sync_tells_only_changes() {
        let mut g = demo::game(None);
        let d = Deck::new(&g, None);
        let rx = d.frames();
        assert_eq!(d.sync(&g), None);
        g.apply(Command::Score { team: crate::model::Team::Home, delta: 1 }).unwrap();
        let m: serde_json::Value = serde_json::from_str(&d.sync(&g).unwrap()).unwrap();
        assert_eq!(m["type"], "deck");
        assert_eq!(m["connected"], false);
        assert_eq!(m["keys"].as_array().unwrap().len(), 32);
        assert_eq!(m["keys"][layout::SCORE]["big"], "3–1");
        assert_eq!(rx.borrow().keys[layout::SCORE].big, "3–1", "the device thread sees it too");
    }

    /// SD-06: keys act on press; New game only when held for two seconds.
    #[test]
    fn new_game_needs_a_hold() {
        let g = demo::game(None);
        let d = Deck::new(&g, None);
        assert_eq!(d.press(&g, layout::NEXT, true), Press::Do(Command::Next));
        assert_eq!(d.press(&g, layout::NEXT, false), Press::Nothing);
        assert_eq!(d.press(&g, layout::SCORE, true), Press::Nothing, "the score key only shows");
        assert_eq!(d.press(&g, layout::NEW_GAME, true), Press::Nothing);
        assert_eq!(d.hold_due(&g), None);
        assert!(matches!(d.press(&g, layout::NEW_GAME, false), Press::Toast(t) if t.contains("Hold")));
        assert_eq!(d.hold_due(&g), None, "let go too soon");

        d.press(&g, layout::NEW_GAME, true);
        d.st.lock().unwrap().held = Some((layout::NEW_GAME, Instant::now() - HOLD));
        assert_eq!(d.hold_due(&g), Some(Command::NewGame));
        assert_eq!(d.hold_due(&g), None, "once");
        assert_eq!(d.press(&g, layout::NEW_GAME, false), Press::Nothing, "letting go after it acted does nothing more");
    }

    /// SD-07: skin and brightness are kept.
    #[test]
    fn settings_are_kept() {
        let g = demo::game(None);
        let dir = std::env::temp_dir().join(format!("rinkdj-deck-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("deck.json");
        let d = Deck::new(&g, Some(file.clone()));
        assert!(d.set_skin("nope").is_err());
        d.set_skin("solarized-dark").unwrap();
        let m: serde_json::Value = serde_json::from_str(&d.set_brightness(150)).unwrap();
        assert_eq!(m["brightness"], 100);
        assert_eq!(m["skin"], "solarized-dark");
        let again = Deck::new(&g, Some(file));
        assert_eq!(again.frames().borrow().skin, "solarized-dark");
        assert_eq!(again.frames().borrow().brightness, 100);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn connected_is_told_once() {
        let g = demo::game(None);
        let d = Deck::new(&g, None);
        assert!(d.set_connected(true).unwrap().contains(r#""connected":true"#));
        assert_eq!(d.set_connected(true), None);
        assert!(d.set_connected(false).is_some());
    }
}
