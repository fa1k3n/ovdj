//! Keeping the player's browser quiet where its sound can only be caught after its volume (Windows, #144).
//!
//! Windows gives a program's sound as it is after that program's own volume, and nothing when it is muted. So the browser is turned
//! down to [`LOW`], where nobody hears it, and [`Lift`] makes what is caught as loud as it was. Windows also remembers a volume for each
//! program, and the browser may be the one the user has for other things: [`Keeper`] says which volumes to set, so that only our player is
//! turned down and the user's own volume comes back.
//!
//! Only what to do is decided here, so that it is tested on every computer; `tap/windows.rs` does it.

use serde::{Deserialize, Serialize};

/// The player's volume: 60 dB down.
pub const LOW: f32 = 0.001;
/// Louder than this cannot come from a player at [`LOW`], with 6 dB to spare for songs that go over full.
const TOO_LOUD: f32 = LOW * 2.0;
/// Samples dropped after the volume was not right: 0.1 s of stereo, while Windows turns it down.
const SETTLE: usize = 8_820;

/// A program's volume as Windows has it.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Volume {
    pub level: f32,
    pub muted: bool,
}

impl Volume {
    pub const FULL: Volume = Volume { level: 1.0, muted: false };
    const PLAYER: Volume = Volume { level: LOW, muted: false };

    /// Our own value. Nobody gets it by hand: Windows' slider goes in steps of 0.01.
    fn is_low(self) -> bool {
        (self.level - LOW).abs() < LOW * 0.01
    }
}

/// Makes the player's sound as loud as it was before Windows turned it down.
pub struct Lift {
    drop: usize,
}

impl Default for Lift {
    /// Nothing is let through before the player has been seen turned down.
    fn default() -> Lift {
        Lift { drop: SETTLE }
    }
}

impl Lift {
    /// `low`: the player was turned down when last looked at. What came in at another volume is silence: a thousand times louder, it
    /// would be a bang in the arena.
    pub fn feed(&mut self, samples: &mut [f32], low: bool) {
        if !low || samples.iter().any(|s| s.abs() > TOO_LOUD) {
            self.drop = SETTLE;
        }
        if self.drop > 0 {
            self.drop = if low { self.drop.saturating_sub(samples.len()) } else { SETTLE };
            samples.fill(0.0);
            return;
        }
        for s in samples {
            *s /= LOW;
        }
    }
}

/// Which volumes to set: ours down, and the user's as it was.
#[derive(Default)]
pub struct Keeper {
    /// What the browser had before we turned it down.
    before: Option<Volume>,
}

impl Keeper {
    /// `before`: kept from a run that did not stop cleanly.
    pub fn new(before: Option<Volume>) -> Keeper {
        Keeper { before }
    }

    /// What to set the player's own volume to, if it is not right.
    pub fn ours(&mut self, now: Volume) -> Option<Volume> {
        if now.is_low() && !now.muted {
            return None;
        }
        if !now.is_low() {
            self.before.get_or_insert(now);
        }
        Some(Volume::PLAYER)
    }

    /// What to set the user's own window of the same browser to: Windows started it with the player's volume.
    pub fn theirs(&self, now: Volume) -> Option<Volume> {
        now.is_low().then(|| self.back())
    }

    /// The browser's volume when the player has stopped.
    pub fn back(&self) -> Volume {
        self.before.unwrap_or(Volume::FULL)
    }

    /// What to keep in case we are not stopped cleanly.
    pub fn before(&self) -> Option<Volume> {
        self.before
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(level: f32) -> Volume {
        Volume { level, muted: false }
    }

    fn fed(l: &mut Lift, value: f32, n: usize, low: bool) -> Vec<f32> {
        let mut s = vec![value; n];
        l.feed(&mut s, low);
        s
    }

    /// Requirements: SP-19.
    #[test]
    fn the_player_is_as_loud_as_it_was_once_it_is_turned_down() {
        let mut l = Lift::default();
        for _ in 0..10 {
            assert!(fed(&mut l, 0.0005, 882, true).iter().all(|s| *s == 0.0), "Windows is still turning it down");
        }
        assert!(fed(&mut l, 0.0005, 882, true).iter().all(|s| (s - 0.5).abs() < 1e-3));
        assert!(fed(&mut l, -0.0013, 882, true).iter().all(|s| (s + 1.3).abs() < 1e-3), "a song may go over full");
    }

    /// Requirements: SP-19.
    #[test]
    fn what_came_at_another_volume_is_silence_and_never_a_bang() {
        let mut l = Lift::default();
        fed(&mut l, 0.0, SETTLE, true);
        // somebody turned it up in Windows, and we have not looked since
        assert!(fed(&mut l, 0.5, 882, true).iter().all(|s| *s == 0.0));
        assert!(fed(&mut l, 0.0005, 882, true).iter().all(|s| *s == 0.0), "the volume is on its way down");
        fed(&mut l, 0.0, SETTLE, true);
        assert!(fed(&mut l, 0.0005, 882, true)[0] > 0.49);
        // seen to be wrong: silent for as long as it is, also when what comes is quiet
        for _ in 0..30 {
            assert!(fed(&mut l, 0.001, 882, false).iter().all(|s| *s == 0.0));
        }
        assert_eq!(fed(&mut l, 0.001, 882, true)[0], 0.0);
    }

    /// Requirements: SP-19.
    #[test]
    fn only_the_player_is_turned_down_and_the_users_volume_comes_back() {
        let mut k = Keeper::default();
        assert_eq!(k.ours(at(0.6)), Some(at(LOW)));
        assert_eq!(k.ours(at(LOW)), None);
        assert_eq!(k.theirs(at(0.3)), None, "the user's own volume is the user's");
        assert_eq!(k.theirs(at(LOW)), Some(at(0.6)), "Windows gave it the player's");
        // turned up in Windows by hand: down again, and what it was before is still that
        assert_eq!(k.ours(at(0.9)), Some(at(LOW)));
        assert_eq!(k.back(), at(0.6));
    }

    /// Requirements: SP-19.
    #[test]
    fn a_muted_browser_plays_for_us_and_is_muted_again() {
        let mut k = Keeper::default();
        let muted = Volume { level: 0.8, muted: true };
        assert_eq!(k.ours(muted), Some(at(LOW)));
        assert_eq!(k.ours(Volume { level: LOW, muted: true }), Some(at(LOW)));
        assert_eq!(k.back(), muted);
    }

    /// Requirements: SP-19.
    #[test]
    fn after_a_crash_the_volume_from_before_it_is_known() {
        let kept: Volume = serde_json::from_str(&serde_json::to_string(&at(0.6)).unwrap()).unwrap();
        let mut k = Keeper::new(Some(kept));
        assert_eq!(k.ours(at(LOW)), None);
        assert_eq!((k.back(), k.before()), (at(0.6), Some(at(0.6))));
        // nothing was kept: our value is never taken for the user's
        let mut k = Keeper::new(None);
        assert_eq!(k.ours(at(LOW)), None);
        assert_eq!((k.back(), k.before()), (Volume::FULL, None));
    }
}
