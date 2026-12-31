//! Lines in the log that somebody who has not paired can cause (#802): the first few are written, and then one a minute says how many more
//! there were. Written each time, they would fill the log, and the system then drops what the engine says of the game.

/// How long, in ms, the lines are counted together.
const MINUTE: u64 = 60_000;

#[derive(Debug)]
pub struct Seldom {
    few: u32,
    /// When the counting began; None: nothing has come lately.
    since: Option<u64>,
    written: u32,
    more: u64,
}

impl Seldom {
    /// `few`: so many are written before they are only counted.
    pub fn after(few: u32) -> Seldom {
        Seldom { few, since: None, written: 0, more: 0 }
    }

    /// One more: is it to be written?
    pub fn write(&mut self, now: u64) -> bool {
        self.since.get_or_insert(now);
        if self.written < self.few {
            self.written += 1;
            return true;
        }
        self.more += 1;
        false
    }

    /// To be asked now and then: once a minute, how many were not written. After a minute with none of those, the next few are written again.
    pub fn more(&mut self, now: u64) -> Option<u64> {
        if now < self.since? + MINUTE {
            return None;
        }
        if self.more == 0 {
            *self = Seldom::after(self.few);
            return None;
        }
        self.since = Some(now);
        Some(std::mem::take(&mut self.more))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: RP-236.
    #[test]
    fn a_flood_is_a_few_lines_and_then_one_a_minute() {
        let mut s = Seldom::after(5);
        let (mut lines, mut told) = (0, 0);
        // three minutes, a hundred a second
        for now in (0..180_000).step_by(10) {
            lines += u64::from(s.write(now));
            if let Some(n) = s.more(now) {
                (lines, told) = (lines + 1, told + n);
            }
        }
        assert_eq!(lines, 5 + 2);
        let last = s.more(180_000).unwrap();
        assert_eq!(5 + told + last, 18_000, "none is lost");
        assert_eq!(s.more(200_000), None);
        assert!(!s.write(230_000), "not yet a minute without one");
        assert_eq!(s.more(240_000), Some(1));
        assert_eq!(s.more(300_000), None);
        assert!(s.write(300_001), "it has been quiet: written again");
    }
}
