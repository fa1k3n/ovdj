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

/// Where one song goes over into another, beat on beat.
#[derive(Clone, Debug, PartialEq)]
pub struct Meet {
    /// Where in the song that goes the other comes in, ms, and where in the other that is: a beat of each.
    pub at: u64,
    pub from: u64,
    /// How long both are heard, ms.
    pub fade: u64,
    /// When each beat of the song that comes in is heard, and where in it that is, ms from the two above; after the last one it
    /// goes on at its own tempo.
    pub knots: Vec<(u32, u32)>,
}

impl Meet {
    /// Where the song that comes in has its own tempo again.
    pub fn own_from(&self) -> u64 {
        self.from + self.knots.last().map_or(0, |k| u64::from(k.1))
    }
}

/// Why two songs do not meet on the beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Apart {
    /// One of them has no beats there that are known.
    Beats,
    /// Their tempos are more than [`MOST`] apart.
    Tempo,
}

/// How much faster or slower a song may be played, and how much more a single beat of it.
pub const MOST: f64 = 0.08;
const MOST_BEAT: f64 = 0.15;
/// The fewest beats to go over on, when the song that goes has no more left.
const FEWEST: usize = 4;
/// The beats may stop this long before the song's out point, ms; more is an ending of its own.
const ENDING: u64 = 2_500;

/// The song that goes: its beats, its out point, and the first moment that the other can come in, ms.
#[derive(Clone, Copy)]
pub struct Goes<'a> {
    pub grid: &'a Grid,
    pub out: u64,
    pub earliest: u64,
    /// At its out point; else as soon as it can.
    pub at_end: bool,
}

/// The song that comes in: its beats, from where it is to play, and its end, ms.
#[derive(Clone, Copy)]
pub struct Comes<'a> {
    pub grid: &'a Grid,
    pub from: u64,
    pub end: u64,
}

/// Where `a` goes over into `b` in `beats` beats of `a`. `b` is played at the tempo of `a`, or at half or twice that, and then
/// eases back to its own over as many beats again. Where both bars are known the bars fall together.
pub fn meet(a: Goes, b: Comes, beats: usize) -> Result<Meet, Apart> {
    let (ga, gb) = (&a.grid.beats, &b.grid.beats);
    // the beats that are there, up to the out point
    let last = a.grid.from(a.out + 1).checked_sub(1).ok_or(Apart::Beats)?;
    let next = a.grid.from(a.earliest);
    let whole = last.checked_sub(beats).map(|i| i - a.grid.place(i).min(i));
    let ends = a.out - u64::from(ga[last]) <= ENDING;
    let (i, n) = match whole {
        Some(i) if a.at_end && i >= next && ends => (i, beats),
        _ if a.at_end && !ends => return Err(Apart::Beats),
        _ => (next, beats.min(last.saturating_sub(next))),
    };
    if n < FEWEST.min(beats) || n == 0 {
        return Err(Apart::Beats);
    }
    let span = |g: &[u32], i: usize, n: usize| Some(f64::from(*g.get(i + n)?) - f64::from(g[i]));
    let even = |g: &[u32], i: usize, n: usize| {
        let mean = span(g, i, n)? / n as f64;
        g[i..=i + n].windows(2).all(|w| (f64::from(w[1] - w[0]) / mean - 1.0).abs() < 0.3).then_some(mean)
    };
    let pa = even(ga, i, n).ok_or(Apart::Beats)?;
    let first = b.grid.from(b.from);
    // Its beats for each of `a`, or the other way round: (beats of a, beats of b) between two knots.
    let mut best: Option<(f64, usize, usize, usize)> = None;
    for (sa, sb) in [(1, 1), (1, 2), (2, 1)] {
        let steps = n / sa;
        if steps == 0 {
            continue;
        }
        // the same place in the bar
        let both = a.grid.every.min(b.grid.every).max(1) as usize;
        let j =
            if sa == sb { (0..both).map(|k| first + k).find(|j| b.grid.place(*j) % both == a.grid.place(i) % both).unwrap_or(first) } else { first };
        let Some(pb) = even(gb, j, steps * sb) else { continue };
        let speed = pb * sb as f64 / (pa * sa as f64);
        if best.is_none_or(|x| (speed - 1.0).abs() < (x.0 - 1.0).abs()) {
            best = Some((speed, j, sa, sb));
        }
    }
    let (speed, j, sa, sb) = best.ok_or(Apart::Beats)?;
    if (speed - 1.0).abs() > MOST {
        return Err(Apart::Tempo);
    }
    let mut knots = vec![(0, 0)];
    for k in 1..=n / sa {
        let (heard, song) = (ga[i + k * sa] - ga[i], gb[j + k * sb] - gb[j]);
        let was: (u32, u32) = knots[k - 1];
        if (f64::from(song - was.1) / f64::from(heard - was.0) - 1.0).abs() > MOST_BEAT {
            return Err(Apart::Beats);
        }
        knots.push((heard, song));
    }
    let fade = u64::from(knots[knots.len() - 1].0);
    // Back to its own tempo, a little more with each beat.
    let step = f64::from(knots[knots.len() - 1].1) / (knots.len() - 1) as f64;
    let back = knots.len();
    let (mut heard, mut song) = (fade as f64, f64::from(knots[back - 1].1));
    for k in 1..back {
        song += step;
        heard += step / (speed + (1.0 - speed) * k as f64 / back as f64);
        knots.push((heard.round() as u32, song.round() as u32));
    }
    let from = u64::from(gb[j]);
    if from + u64::from(knots[knots.len() - 1].1) + 1_000 > b.end {
        return Err(Apart::Beats);
    }
    Ok(Meet { at: u64::from(ga[i]), from, fade, knots })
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

    fn even(first_ms: u32, step: f64, n: usize, every: u8, first: u8) -> Grid {
        Grid { beats: (0..n).map(|i| first_ms + (i as f64 * step).round() as u32).collect(), every, first }
    }
    fn goes(grid: &Grid, out: u64, earliest: u64, at_end: bool) -> Goes<'_> {
        Goes { grid, out, earliest, at_end }
    }
    fn comes(grid: &Grid, from: u64) -> Comes<'_> {
        Comes { grid, from, end: 200_000 }
    }

    /// Requirements: RP-138.
    #[test]
    fn two_songs_meet_on_the_beat_and_on_the_bar() {
        // 120 a minute, bars from beat 2; and 125, bars from beat 1.
        let (a, b) = (even(300, 500.0, 200, 4, 2), even(100, 480.0, 300, 4, 1));
        let m = meet(goes(&a, 100_000, 5_000, true), comes(&b, 0), 8).unwrap();
        // The last beat before the out point is 199; 8 before that is 191, and its bar begins at 190.
        assert_eq!((m.at, m.from, m.fade), (300 + 190 * 500, 100 + 480, 4_000));
        assert_eq!(m.knots[..9], [0, 1, 2, 3, 4, 5, 6, 7, 8].map(|k| (k * 500, k * 480)));
        // Then faster and faster to its own tempo: each beat takes less time, never less than its own.
        let steps: Vec<u32> = m.knots[8..].windows(2).map(|w| w[1].0 - w[0].0).collect();
        assert!(steps.len() == 8 && steps.windows(2).all(|w| w[1] <= w[0]) && steps[7] >= 480 && steps[0] < 500, "{steps:?}");
        assert_eq!(m.own_from(), 580 + 16 * 480);
        // Asked for early: on the next beat (the third of its bar), and in the same place of the other's bar.
        let m = meet(goes(&a, 100_000, 5_900, false), comes(&b, 0), 8).unwrap();
        let beat = a.from(m.at);
        assert_eq!((m.at, a.place(beat), b.place(b.from(m.from))), (6_300, 2, 2));
        // Too late for the whole of it: on what is left, but not on fewer than four.
        assert_eq!(meet(goes(&a, 100_000, 97_000, true), comes(&b, 0), 8).unwrap().fade, 2_500);
        assert_eq!(meet(goes(&a, 100_000, 99_000, true), comes(&b, 0), 8), Err(Apart::Beats));
    }

    /// Requirements: RP-138.
    #[test]
    fn a_song_at_twice_or_half_the_tempo_meets_every_other_beat() {
        let a = even(0, 700.0, 200, 1, 0);
        let m = meet(goes(&a, 100_000, 0, false), comes(&even(0, 360.0, 400, 1, 0), 0), 8).unwrap();
        assert_eq!(m.knots[..3], [(0, 0), (700, 720), (1_400, 1_440)]);
        let m = meet(goes(&a, 100_000, 0, false), comes(&even(0, 1_380.0, 200, 1, 0), 0), 8).unwrap();
        assert_eq!((m.knots[1], m.fade), ((1_400, 1_380), 5_600));
    }

    /// Requirements: RP-138.
    #[test]
    fn songs_too_far_apart_or_without_beats_do_not_meet() {
        let a = even(0, 500.0, 200, 1, 0);
        let apart = |b: &Grid| meet(goes(&a, 100_000, 0, true), comes(b, 0), 8).unwrap_err();
        assert_eq!(apart(&even(0, 455.0, 300, 1, 0)), Apart::Tempo);
        assert_eq!(apart(&even(0, 545.0, 300, 1, 0)), Apart::Tempo);
        assert!(meet(goes(&a, 100_000, 0, true), comes(&even(0, 461.0, 300, 1, 0), 0), 8).is_ok());
        assert_eq!(apart(&Grid::default()), Apart::Beats);
        assert_eq!(meet(goes(&Grid::default(), 100_000, 0, true), comes(&a, 0), 8), Err(Apart::Beats));
        // An ending without a beat, 5 s long, is not cut into.
        assert_eq!(meet(goes(&a, 104_500, 0, true), comes(&a, 0), 8), Err(Apart::Beats));
        // A hole in the beats.
        let mut hole = a.clone();
        hole.beats.retain(|b| !(97_000..98_500).contains(b));
        assert_eq!(meet(goes(&hole, 100_000, 0, true), comes(&a, 0), 8), Err(Apart::Beats));
        // From its start point on, or where it was; and not into its last moments.
        assert_eq!(meet(goes(&a, 100_000, 0, true), comes(&a, 40_100), 8).unwrap().from, 40_500);
        assert_eq!(meet(goes(&a, 100_000, 0, true), Comes { grid: &a, from: 95_000, end: 100_000 }, 8), Err(Apart::Beats));
    }
}
