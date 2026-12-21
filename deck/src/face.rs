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
    /// An icon name from the clients' icon set, one of the RCP lane icons ([`ICONS`]), or a lane's own SVG path
    /// data (checked by [`path_data`]).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// The skin token of the key's colour, or a lane's own colour as `#rrggbb`; empty for a blank key.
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

/// The built-in lane icons of RCP (`ICON name`, rcp/src/gametype.rs), which the deck draws with its own pictures.
pub const ICONS: [&str; 18] = [
    "music", "crowd", "mic", "puck", "net", "pause", "whistle", "bolt", "burst", "horn", "drum", "bell", "loop", "trophy", "swap", "flag", "star",
    "clock",
];

/// A lane's colour: `#rrggbb`, in lower case; anything else is not one.
pub fn color(s: &str) -> Option<String> {
    let h = s.trim().strip_prefix('#')?;
    (h.len() == 6 && h.chars().all(|c| c.is_ascii_hexdigit())).then(|| format!("#{}", h.to_ascii_lowercase()))
}

/// SVG path data for a 24 × 24 box, as RCP lets it through (`ICON "M4 4h16v16H4z"`): path commands, numbers,
/// commas and spaces only, so it can never be markup or script.
pub fn path_data(s: &str) -> bool {
    (2..=2000).contains(&s.len()) && s.starts_with(['M', 'm']) && s.chars().all(|c| "MmLlHhVvCcSsQqTtAaZz0123456789.,+-eE ".contains(c))
}

/// A lane's icon as the deck takes it: a built-in name, or path data; anything else (markup, a name this deck
/// does not know) is not one, and the key keeps the icon it picks itself.
pub fn icon(s: &str) -> Option<String> {
    let t = s.trim();
    (ICONS.contains(&t) || path_data(t)).then(|| t.to_string())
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

    /// SD-17: a lane's colour and icon are taken only when they are what RCP allows.
    #[test]
    fn lane_colours_and_icons_are_checked() {
        assert_eq!(color("#4A7BD0"), Some("#4a7bd0".into()));
        for bad in ["red", "#abc", "#12345g", "4a7bd0", "#4a7bd0ff", "url(#x)"] {
            assert_eq!(color(bad), None, "{bad}");
        }
        assert_eq!(icon("horn"), Some("horn".into()));
        assert_eq!(icon("M4 4h16v16H4z"), Some("M4 4h16v16H4z".into()));
        assert_eq!(icon("m12 3 2.7 5.6-1e1,2Z"), Some("m12 3 2.7 5.6-1e1,2Z".into()));
        for bad in ["", "M", "goal", "Horn", "<script>", "M4 4\"/><script>", "M4 4h16 url(x)", "4 4h16", "M1 1 &amp;"] {
            assert_eq!(icon(bad), None, "{bad}");
        }
        assert_eq!(icon(&format!("M{}", "1 ".repeat(1500))), None, "too long");
    }

    #[test]
    fn blank_is_nothing_shown() {
        assert!(KeyFace::default().is_blank());
        assert!(!KeyFace { big: "2–1".into(), ..KeyFace::default() }.is_blank());
    }
}
