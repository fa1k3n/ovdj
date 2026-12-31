//! How long a box keeps a Spotify login that nobody asked it to keep (#733). A box is lent out, and a login is not to outlive its owner
//! there: it goes after [`IDLE_H`] hours without a Spotify song, and when its device has been away for [`AWAY_H`]. No I/O, and by the
//! engine's own clock: a wrong time on the box does not matter.

/// Longer than from the warm-up of one game to that of the next on the same day.
pub const IDLE_H: u64 = 6;
/// Longer than a game with its warm-up: a phone that sleeps in one must not end the music.
pub const AWAY_H: u64 = 4;
const HOUR: u64 = 3_600_000;

/// Why it goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Idle,
    Away,
}

/// What there is now, for [`Watch::look`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Now<'a> {
    /// Whose login it is; None when nobody is logged in, or it is to be kept.
    pub device: Option<&'a str>,
    /// That device is connected.
    pub here: bool,
    /// A Spotify song plays.
    pub sounds: bool,
    /// One is on a lane, if only paused.
    pub on: bool,
}

pub struct Watch {
    /// ms.
    idle: u64,
    away: u64,
    device: Option<String>,
    sounded: u64,
    seen: u64,
}

impl Default for Watch {
    fn default() -> Watch {
        Watch { idle: IDLE_H * HOUR, away: AWAY_H * HOUR, device: None, sounded: 0, seen: 0 }
    }
}

impl Watch {
    /// Other times, ms: a test cannot wait for hours.
    pub fn within(idle: u64, away: u64) -> Watch {
        Watch { idle, away, ..Watch::default() }
    }

    pub fn look(&mut self, w: Now, now: u64) -> Option<Over> {
        if w.device != self.device.as_deref() {
            self.device = w.device.map(String::from);
            (self.sounded, self.seen) = (now, now);
        }
        w.device?;
        if w.sounds {
            self.sounded = now;
        }
        if w.here {
            self.seen = now;
        }
        let over = if now >= self.sounded + self.idle {
            Over::Idle
        } else if now >= self.seen + self.away && !w.on {
            Over::Away
        } else {
            return None;
        };
        // said once
        (self.sounded, self.seen) = (now, now);
        Some(over)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOGIN: Now = Now { device: Some("Bench tablet"), here: true, sounds: false, on: false };

    /// Requirements: SP-24.
    #[test]
    fn six_hours_without_a_song_end_it() {
        let mut w = Watch::default();
        assert_eq!(w.look(LOGIN, HOUR), None);
        assert_eq!(w.look(Now { sounds: true, on: true, ..LOGIN }, 5 * HOUR), None);
        assert_eq!(w.look(LOGIN, 11 * HOUR - 1), None);
        assert_eq!(w.look(LOGIN, 11 * HOUR), Some(Over::Idle));
        assert_eq!(w.look(LOGIN, 11 * HOUR + 50), None, "once");
        // a song that only waits does not count
        let mut w = Watch::default();
        w.look(LOGIN, 0);
        assert_eq!(w.look(Now { on: true, ..LOGIN }, 6 * HOUR), Some(Over::Idle));
        // another login begins anew, and so does one that was kept until now
        w.look(LOGIN, 7 * HOUR);
        assert_eq!(w.look(Now { device: None, ..LOGIN }, 100 * HOUR), None);
        assert_eq!(w.look(LOGIN, 200 * HOUR), None);
        assert_eq!(w.look(LOGIN, 206 * HOUR), Some(Over::Idle));
    }

    /// Requirements: SP-25.
    #[test]
    fn four_hours_without_the_device_end_it_but_never_in_a_song() {
        let gone = Now { here: false, ..LOGIN };
        let mut w = Watch::default();
        w.look(LOGIN, HOUR);
        assert_eq!(w.look(gone, 5 * HOUR - 1), None);
        let song = Now { sounds: true, on: true, ..gone };
        assert_eq!(w.look(song, 5 * HOUR), None);
        assert_eq!(w.look(Now { sounds: false, ..song }, 5 * HOUR + 1), None, "paused");
        assert_eq!(w.look(gone, 5 * HOUR + 2), Some(Over::Away));
        // it came back in time
        let mut w = Watch::default();
        w.look(gone, 0);
        w.look(LOGIN, 3 * HOUR);
        assert_eq!(w.look(gone, 5 * HOUR), None);
    }
}
