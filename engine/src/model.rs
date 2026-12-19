//! The library: slots of tracks and the queue, as stored on disk and sent to clients.

use serde::{Deserialize, Serialize};

/// Where a track's audio comes from.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    /// A file on this machine; `path` is its location.
    Local,
    /// A Spotify track; `path` is its URI. Played through Spotify Connect (not yet: simulated).
    Spotify,
    /// An internet stream; `path` is its URL (not yet: simulated).
    Stream,
}

/// How a slot picks its next track.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    /// In order, first waiting track first.
    Sequence,
    /// Any waiting track.
    Random,
    /// Any waiting track; the order can be reshuffled.
    Shuffle,
    /// In order, and the slot keeps playing until it runs out.
    Playlist,
}

/// Whether a track has played in this game.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Played {
    /// Waiting.
    #[default]
    #[serde(rename = "w")]
    W,
    /// Played; grayed out in the clients until a new game.
    #[serde(rename = "x")]
    X,
}

/// Which team a goal slot belongs to.
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Team {
    Home,
    Away,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Track {
    /// Title.
    pub t: String,
    /// Artist.
    pub a: String,
    pub src: Source,
    /// File path, Spotify URI or stream URL.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    /// Length in seconds.
    pub dur: f64,
    /// Where playing starts, in seconds.
    #[serde(default)]
    pub start: f64,
    /// How long it plays from the start, in seconds; 0 plays to the end.
    #[serde(default)]
    pub len: f64,
    #[serde(default)]
    pub st: Played,
}

impl Track {
    /// Where playing stops, in seconds.
    pub fn end(&self) -> f64 {
        if self.len > 0.0 { self.dur.min(self.start + self.len) } else { self.dur }
    }
}

/// A button's worth of tracks: home goal, pause music, penalty, …
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Slot {
    pub id: String,
    pub name: String,
    /// The skin token of the slot's colour, such as `--home`.
    pub c: String,
    pub mode: Mode,
    /// Keyboard and Stream Deck keys, as shown on the button.
    #[serde(default)]
    pub keys: String,
    /// Icon name.
    #[serde(default)]
    pub ic: String,
    /// A goal slot: playing it adds one to this team's score.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub team: Option<Team>,
    /// It interrupts what plays, which resumes after it.
    #[serde(default)]
    pub interrupt: bool,
    /// When a track ends, the slot's next track follows.
    #[serde(default)]
    pub continuous: bool,
    /// The index of the track it plays next; none when all have played.
    #[serde(default)]
    pub next: Option<usize>,
    pub tracks: Vec<Track>,
}
