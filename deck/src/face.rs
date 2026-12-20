//! What a key shows, and what goes between a deck's owner (the engine, or rinkdj-deck) and the device thread.

use serde::Serialize;

pub const COLS: usize = 8;
pub const ROWS: usize = 4;
/// The keys of a Stream Deck XL.
pub const KEYS: usize = COLS * ROWS;

/// The skins a deck is drawn in (the desktop client's, clients/qt/skins.json).
pub const SKINS: [&str; 3] = ["lcars", "solarized-dark", "solarized-light"];

/// What a key shows. Colours are skin tokens (`home`, `acc`, …), so every client draws it in its own skin.
#[derive(Serialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct KeyFace {
    /// The name on the key.
    pub label: String,
    /// A second, smaller line: the next track of a slot, a hint.
    pub sub: String,
    /// Large text, for numbers: the score, the clock, time left.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub big: String,
    /// An icon name from the clients' icon set.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// The skin token of the key's colour; empty for a blank key.
    pub color: String,
    /// Lit: the slot that plays, a switch that is on.
    pub lit: bool,
    /// Gray: a slot whose tracks have all played, a key with nothing to act on.
    pub gray: bool,
    /// Acts only when held for two seconds.
    pub hold: bool,
    /// Pressing it does something.
    pub press: bool,
}

impl KeyFace {
    pub fn is_blank(&self) -> bool {
        self.label.is_empty() && self.big.is_empty() && self.icon.is_empty()
    }
}

/// What the device thread shows.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    pub keys: Vec<KeyFace>,
    pub skin: String,
    pub brightness: u8,
}

/// From the device thread.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Connected(bool),
    Key { key: usize, down: bool },
}

/// m:ss, rounded up, so 0:00 is the end.
pub fn mmss(s: f64) -> String {
    let s = s.max(0.0).ceil() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mmss_rounds_up() {
        assert_eq!(mmss(80.0), "1:20");
        assert_eq!(mmss(79.2), "1:20");
        assert_eq!(mmss(0.0), "0:00");
        assert_eq!(mmss(-3.0), "0:00");
        assert_eq!(mmss(1200.0), "20:00");
    }

    #[test]
    fn blank_is_nothing_shown() {
        assert!(KeyFace::default().is_blank());
        assert!(!KeyFace { big: "2–1".into(), ..KeyFace::default() }.is_blank());
    }
}
