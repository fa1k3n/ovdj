//! Spotify (requirements/03-sp-spotify.md): the rinkdj-spotify crate, shared with the RCP server, and the engine's
//! tracks made from what it looks up.

pub use ::spotify::*;

use crate::model::{Played, Source};

/// A looked-up Spotify track as the engine's track.
pub fn track(t: ::spotify::Track) -> crate::model::Track {
    crate::model::Track {
        t: t.title,
        a: t.artist,
        src: Source::Spotify,
        path: Some(t.uri),
        dur: t.ms as f64 / 1000.0,
        start: 0.0,
        len: 0.0,
        st: Played::W,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_looked_up_track_is_a_spotify_track_waiting() {
        let t = super::track(::spotify::Track { uri: "spotify:track:x".into(), title: "JUMP".into(), artist: "BLACKPINK".into(), ms: 182_500 });
        assert_eq!((t.t.as_str(), t.a.as_str(), t.dur, t.path.as_deref()), ("JUMP", "BLACKPINK", 182.5, Some("spotify:track:x")));
        assert_eq!((t.src, t.st), (super::Source::Spotify, super::Played::W));
    }
}
