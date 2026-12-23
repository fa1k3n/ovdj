//! Where a song's beats are (#220), as measured ([`crate::tempo`]) and as the media index keeps it: for one song to go over into
//! another beat on beat.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Where a song's beats are.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Grid {
    /// Each beat, ms from the file's beginning, going up.
    pub beats: Vec<u32>,
    /// How many beats before the same comes again, and the first beat it begins with: 4 when a bar can be told, 2 when only that
    /// one beat is strong and the next is not, 1 when nothing can.
    pub every: u8,
    pub first: u8,
}

/// In the media index: a word, `4.1.` (every, first) and then each beat as how long it is after the one before, ms, in two letters
/// or digits; empty when the song has no beats.
impl Serialize for Grid {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.word())
    }
}

impl<'a> Deserialize<'a> for Grid {
    fn deserialize<D: Deserializer<'a>>(d: D) -> Result<Grid, D::Error> {
        // What cannot be read is as no beats; it is measured again when the file changes.
        Ok(Grid::read(&String::deserialize(d)?).unwrap_or_default())
    }
}

const LETTERS: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz-_";
/// The longest step two letters hold.
const STEP: u32 = 64 * 64 - 1;

impl Grid {
    fn word(&self) -> String {
        if self.beats.is_empty() {
            return String::new();
        }
        // the first beat may be far in: its place is written out
        let mut w = format!("{}.{}.{}.", self.every, self.first, self.beats[0]);
        for b in self.beats.windows(2) {
            let step = (b[1] - b[0]).min(STEP) as usize;
            w.push(LETTERS[step / 64] as char);
            w.push(LETTERS[step % 64] as char);
        }
        w
    }

    fn read(w: &str) -> Option<Grid> {
        let mut parts = w.splitn(4, '.');
        let (every, first, start) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
        if !matches!(every, 1 | 2 | 4) || first >= every {
            return None;
        }
        let digit = |c: u8| LETTERS.iter().position(|l| *l == c).map(|i| i as u32);
        let mut beats: Vec<u32> = vec![start];
        for two in parts.next()?.as_bytes().chunks(2) {
            let step = digit(two[0])? * 64 + digit(*two.get(1)?)?;
            beats.push(beats.last()?.checked_add(step).filter(|_| step > 0)?);
        }
        Some(Grid { beats, every, first })
    }

    /// The beat's place in what comes again: 0 is where it begins.
    pub fn place(&self, beat: usize) -> usize {
        let every = self.every.max(1) as usize;
        (beat + every - self.first as usize % every) % every
    }

    /// The first beat at or after `ms`.
    pub fn from(&self, ms: u64) -> usize {
        self.beats.partition_point(|b| u64::from(*b) < ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: RP-135.
    #[test]
    fn a_grid_is_kept_as_a_word() {
        let g = Grid { beats: vec![61_234, 61_234 + 500, 61_234 + 1001, 61_234 + 1002, 61_234 + 5_000], every: 4, first: 3 };
        let w = serde_json::to_string(&g).unwrap();
        assert_eq!(w, r#""4.3.61234.7q7r01-U""#);
        assert_eq!(serde_json::from_str::<Grid>(&w).unwrap(), g);
        assert_eq!((0..5).map(|b| g.place(b)).collect::<Vec<_>>(), [1, 2, 3, 0, 1]);
        assert_eq!((g.from(0), g.from(61_234), g.from(61_235), g.from(99_999)), (0, 0, 1, 5));
        for bad in ["", "4.3", "4.4.0.", "3.0.0.7q", "4.0.0.7", "4.0.0.00", "4.0.0.å", "x"] {
            assert_eq!(serde_json::from_str::<Grid>(&format!("{bad:?}")).unwrap(), Grid::default(), "{bad}");
        }
    }
}
