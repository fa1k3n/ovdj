//! How fast a song goes (#134): its beats a minute, measured from the file's sound in the same reading as its loudness.
//! What starts (drums, chords) is a peak in how much each band grows from one look to the next; the tempo is the step at
//! which those peaks come back. A song goes as well at half or twice its tempo, and the one nearer 125 is taken: right for drums
//! from about 88 to 172, while a slower or faster song may be given twice or half its tempo.
//!
//! And where its beats are ([`Grid`], #220), for one song to go over into another beat on beat: the way through the song that
//! meets the most of what starts, with steps as near the tempo as a drummer keeps it.

use std::sync::Arc;

use crate::grid::Grid;
use crate::spectrum::fft;

/// The samples in one look, and how many looks a second.
const N: usize = 1024;
const FPS: u32 = 100;
const BANDS: usize = 24;
/// The bands of a bass drum, up to about 160 Hz.
const LOW: usize = 6;
/// Samples a second enough to hear which notes sound, and how many of them are looked at (0.4 s: each note by itself).
const COARSE: usize = 5_500;
const NOTE: usize = 2048;
/// The notes, from the A under the bass clef up four octaves.
const NOTES: usize = 48;
const LOWEST: f32 = 60.0;
const HIGHEST: f32 = 200.0;
/// Under this the peaks come back no better than chance: no tempo.
const SURE: f32 = 0.12;
/// A shorter song has too few beats to count.
const SHORTEST: f32 = 8.0;

/// The longest song whose beats are looked for, minutes: what is needed for it is kept until its end.
const LONGEST: usize = 30;
/// A look sees what starts this long after its own beginning, ms (measured on the made-up drums of the tests).
const SEEN: f32 = 14.0;

/// Listens to a file from its beginning.
pub struct Beats {
    channels: usize,
    hop: usize,
    fps: f32,
    mono: Vec<f32>,
    window: Vec<f32>,
    /// The first bin of each band, and one past the last.
    edges: Vec<usize>,
    last: Vec<f32>,
    growth: Vec<f32>,
    /// How much the low bands grew: the bass drum.
    low: Vec<f32>,
    /// The song at a [`COARSE`]th of its rate, for its notes; what waits for the next of those samples, and of how many it is the sum.
    notes: Vec<f32>,
    some: (f32, usize),
    coarse: usize,
}

impl Beats {
    pub fn new(channels: u32, rate: u32) -> Beats {
        let hop = (rate / FPS).max(1) as usize;
        let top = (rate as f32 / 2.0).min(10_000.0);
        let mut edges: Vec<usize> =
            (0..=BANDS).map(|b| (40.0 * (top / 40.0).powf(b as f32 / BANDS as f32) * N as f32 / rate as f32) as usize).collect();
        // at least one bin a band
        for i in 1..edges.len() {
            edges[i] = edges[i].max(edges[i - 1] + 1).min(N / 2);
        }
        Beats {
            channels: channels.max(1) as usize,
            hop,
            fps: rate as f32 / hop as f32,
            mono: Vec::new(),
            window: (0..N).map(|i| 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / N as f32).cos()).collect(),
            edges,
            last: vec![0.0; BANDS],
            growth: Vec::new(),
            low: Vec::new(),
            notes: Vec::new(),
            some: (0.0, 0),
            coarse: (rate as usize / COARSE).max(1),
        }
    }

    /// The next samples, whole frames.
    pub fn add(&mut self, samples: &[f32]) {
        let from = self.mono.len();
        self.mono.extend(samples.chunks_exact(self.channels).map(|f| f.iter().sum::<f32>() / f.len() as f32));
        if self.notes.len() < LONGEST * 60 * COARSE {
            for x in &self.mono[from..] {
                self.some = (self.some.0 + x, self.some.1 + 1);
                if self.some.1 == self.coarse {
                    self.notes.push(self.some.0 / self.coarse as f32);
                    self.some = (0.0, 0);
                }
            }
        }
        let mut at = 0;
        while at + N <= self.mono.len() {
            let mut re: Vec<f32> = self.mono[at..at + N].iter().zip(&self.window).map(|(x, w)| x * w).collect();
            let mut im = vec![0.0; N];
            fft(&mut re, &mut im);
            let (mut grown, mut low) = (0.0, 0.0);
            for b in 0..BANDS {
                let bins = self.edges[b]..self.edges[b + 1].max(self.edges[b]);
                let sum: f32 = bins.map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt()).sum();
                let level = (1.0 + 10.0 * sum).ln();
                let more = (level - self.last[b]).max(0.0);
                grown += more;
                if b < LOW {
                    low += more;
                }
                self.last[b] = level;
            }
            self.growth.push(grown);
            self.low.push(low);
            // hop is at most N for every rate up to 102 kHz; past that looks are further apart than long
            at += self.hop;
        }
        self.mono.drain(..at.min(self.mono.len()));
    }

    /// Beats a minute, whole; None for a song too short, or without a beat to find.
    pub fn tempo(&self) -> Option<u32> {
        self.found().map(|(bpm, _)| bpm.round() as u32)
    }

    /// Where the beats are, `tagged` being the tempo the file's tag gives: it says which of a tempo and its double is meant.
    /// None for a song without a beat to find, or a very long one.
    pub fn grid(&self, tagged: Option<u32>) -> Option<Arc<Grid>> {
        let (mut bpm, peaks) = self.found()?;
        let n = peaks.len();
        if n > LONGEST * 60 * FPS as usize {
            return None;
        }
        if let Some(t) = tagged.filter(|t| *t > 0) {
            for near in [bpm * 2.0, bpm / 2.0] {
                if (near / t as f32 - 1.0).abs() < 0.03 {
                    bpm = near;
                }
            }
        }
        let step = 60.0 * self.fps / bpm;
        let spread = (peaks.iter().map(|p| p * p).sum::<f32>() / n as f32).sqrt();
        // The best way to each look: what starts there, and the best way to a beat before it, less for a step that is off.
        let mut best = vec![0.0f32; n];
        let mut from = vec![usize::MAX; n];
        let (near, far) = ((step * 0.7) as usize, (step * 1.4) as usize);
        let cost: Vec<f32> = (0..=far).map(|d| 400.0 * (d.max(1) as f32 / step).ln().powi(2)).collect();
        for i in 0..n {
            let mut top = (0.0, usize::MAX);
            for d in near..=far.min(i) {
                let x = best[i - d] - cost[d];
                if x > top.0 {
                    top = (x, i - d);
                }
            }
            best[i] = (peaks[i] / spread).min(6.0) + top.0;
            from[i] = top.1;
        }
        let mut at = (n.saturating_sub(far)..n).max_by(|a, b| best[*a].total_cmp(&best[*b]))?;
        let mut way = vec![at];
        while from[at] != usize::MAX {
            at = from[at];
            way.push(at);
        }
        way.reverse();
        // Between two looks: the top of a curve through three.
        let fine = |i: usize| -> (f32, f32) {
            let top = (i.saturating_sub(1)..(i + 2).min(n)).max_by(|a, b| peaks[*a].total_cmp(&peaks[*b])).unwrap_or(i);
            let (a, b, c) = (peaks[top.saturating_sub(1)], peaks[top], peaks[(top + 1).min(n - 1)]);
            let bend = a - 2.0 * b + c;
            let off = if bend < 0.0 { (0.5 * (a - c) / bend).clamp(-0.5, 0.5) } else { 0.0 };
            (top as f32 + off, b.max(0.0))
        };
        let seen: Vec<(f32, f32)> = way.iter().map(|i| fine(*i)).collect();
        // One beat seen a little early or late is not the drummer: each is put on the line through those around it.
        const AROUND: usize = 6;
        let even: Vec<f32> = (0..seen.len())
            .map(|k| {
                let (a, b) = (k.saturating_sub(AROUND), (k + AROUND + 1).min(seen.len()));
                let (mut w, mut x, mut y, mut xx, mut xy) = (1e-9f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
                for j in a..b {
                    let (t, s) = (j as f64 - k as f64, f64::from(seen[j].1.min(6.0 * spread) + 0.05 * spread));
                    let p = f64::from(seen[j].0);
                    (w, x, y, xx, xy) = (w + s, x + s * t, y + s * p, xx + s * t * t, xy + s * t * p);
                }
                let slope = w * xx - x * x;
                (if slope > 1e-6 { (y * xx - x * xy) / slope } else { y / w }) as f32
            })
            .collect();
        let beats: Vec<u32> = even.iter().map(|b| ((b / self.fps * 1000.0) + SEEN).max(0.0).round() as u32).collect();
        if beats.len() < 8 || beats.windows(2).any(|w| w[1] <= w[0]) {
            return None;
        }
        let (every, first) = self.bar(&way);
        Some(Arc::new(Grid { beats, every, first }))
    }

    /// Which beats begin a bar, or are the strong ones of two: where the bass drum is, and where the sound becomes another one
    /// (the chord changes). Only what is clear is said.
    fn bar(&self, way: &[usize]) -> (u8, u8) {
        // which notes sound from each beat on
        let rate = self.fps * self.hop as f32 / self.coarse as f32;
        let sound: Vec<[f32; NOTES]> = way
            .iter()
            .map(|i| {
                let from = ((*i as f32 / self.fps + SEEN / 1000.0) * rate) as usize;
                let mut re: Vec<f32> = (0..NOTE)
                    .map(|k| self.notes.get(from + k).copied().unwrap_or(0.0) * (0.5 - 0.5 * (std::f32::consts::TAU * k as f32 / NOTE as f32).cos()))
                    .collect();
                let mut im = vec![0.0; NOTE];
                fft(&mut re, &mut im);
                let mut s = [0.0f32; NOTES];
                for (k, s) in s.iter_mut().enumerate() {
                    let f = 55.0 * 2f32.powf((k as f32 - 0.5) / 12.0) * NOTE as f32 / rate;
                    let to = (f * 2f32.powf(1.0 / 12.0)).ceil() as usize;
                    *s = (f.round() as usize..to.min(NOTE / 2)).map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt()).fold(0.0, f32::max);
                }
                // how loud it is does not matter
                let all = s.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
                s.map(|x| x / all)
            })
            .collect();
        let drum: Vec<f32> = way[..sound.len()]
            .iter()
            .map(|i| self.low[i.saturating_sub(1)..(i + 2).min(self.low.len())].iter().fold(0.0f32, |a, b| a.max(*b)))
            .collect();
        // Against how it sounded two beats before, as a snare comes back by then. A new chord is another sound for two beats: what
        // counts is where that begins.
        let changed: Vec<f32> = (0..sound.len())
            .map(|i| if i < 2 { 0.0 } else { sound[i].iter().zip(&sound[i - 2]).map(|(a, b)| (a - b).powi(2)).sum::<f32>().sqrt() })
            .collect();
        let news: Vec<f32> = (0..changed.len()).map(|i| if i == 0 { 0.0 } else { changed[i] - changed[i - 1] }).collect();
        let tell = |x: &[f32], every: usize| -> Option<(usize, f32)> {
            // each place's mean, against how much one beat differs from the next of the same place
            let of = |p: usize| x.iter().skip(p).step_by(every).copied().collect::<Vec<f32>>();
            let sums: Vec<(f32, f32, f32)> = (0..every)
                .map(|p| {
                    let v = of(p);
                    let m = v.iter().sum::<f32>() / v.len().max(1) as f32;
                    (m, v.iter().map(|a| (a - m).powi(2)).sum::<f32>() / v.len().max(1) as f32, v.len() as f32)
                })
                .collect();
            let top = (0..every).max_by(|a, b| sums[*a].0.total_cmp(&sums[*b].0))?;
            let other = (0..every).filter(|p| *p != top).max_by(|a, b| sums[*a].0.total_cmp(&sums[*b].0))?;
            let (a, b) = (sums[top], sums[other]);
            let sure = (a.0 - b.0) / (a.1 / a.2.max(1.0) + b.1 / b.2.max(1.0) + 1e-6).sqrt();
            (a.2 >= 6.0).then_some((top, sure))
        };
        const CLEAR: f32 = 4.0;
        let two = tell(&drum, 2).filter(|(_, sure)| *sure >= CLEAR);
        let four = [tell(&news, 4), tell(&drum, 4)].into_iter().flatten().filter(|(_, sure)| *sure >= CLEAR).max_by(|a, b| a.1.total_cmp(&b.1));
        match (four, two) {
            // a bar begins with a strong beat, when it is known which those are
            (Some((f, _)), Some((t, _))) if f % 2 == t => (4, f as u8),
            (_, Some((t, _))) => (2, t as u8),
            (Some((f, _)), None) => (4, f as u8),
            _ => (1, 0),
        }
    }

    /// The tempo, and how much starts at each look, over what is around it.
    fn found(&self) -> Option<(f32, Vec<f32>)> {
        let n = self.growth.len();
        if (n as f32) < SHORTEST * self.fps {
            return None;
        }
        // over what is around it
        let half = (self.fps / 4.0) as usize;
        let mut sums = vec![0.0f64];
        for g in &self.growth {
            sums.push(sums.last().unwrap() + f64::from(*g));
        }
        let mut peaks: Vec<f32> = (0..n)
            .map(|i| {
                let (a, b) = (i.saturating_sub(half), (i + half + 1).min(n));
                (self.growth[i] - ((sums[b] - sums[a]) / (b - a) as f64) as f32).max(0.0)
            })
            .collect();
        let mean = peaks.iter().sum::<f32>() / n as f32;
        peaks.iter_mut().for_each(|p| *p -= mean);
        let power = peaks.iter().map(|p| p * p).sum::<f32>() / n as f32;
        if power <= 1e-6 {
            return None;
        }
        // how alike the song is to itself, so many looks later
        let alike = |lag: usize| -> f32 {
            if lag + n / 4 >= n {
                return 0.0;
            }
            peaks.iter().zip(&peaks[lag..]).map(|(a, b)| a * b).sum::<f32>() / (n - lag) as f32 / power
        };
        let most = (8.5 * 60.0 * self.fps / LOWEST) as usize + 2;
        let known: Vec<f32> = (0..=most).map(alike).collect();
        let between = |x: f32| {
            let i = x as usize;
            known[i] + (known[i + 1] - known[i]) * (x - i as f32)
        };
        let step = |bpm: f32| 60.0 * self.fps / bpm;
        let score = |bpm: f32| {
            let t = step(bpm);
            let on = (1..=8).map(|k| between(k as f32 * t)).sum::<f32>() / 8.0;
            let far = (bpm / 125.0).log2() / 0.9;
            on * (-0.5 * far * far).exp()
        };
        let tempos = (0..=((HIGHEST - LOWEST) * 4.0) as usize).map(|i| LOWEST + i as f32 / 4.0);
        let (rough, _) = tempos.map(|b| (b, score(b))).max_by(|a, b| a.1.total_cmp(&b.1))?;
        // finer, from beats further apart
        let beats = ((n as f32 / 2.0 / step(rough)) as usize).clamp(8, 32);
        let fine = |bpm: f32| {
            let t = step(bpm);
            (1..=beats).map(|k| alike((k as f32 * t).round() as usize)).sum::<f32>() / beats as f32
        };
        let (bpm, sure) = (-12..=12).map(|i| rough + i as f32 / 4.0).map(|b| (b, fine(b))).max_by(|a, b| a.1.total_cmp(&b.1))?;
        if sure.max(score(rough)) < SURE {
            return None;
        }
        // Three beats are as far as two of a tempo two thirds as fast, whose every other beat is then on what comes between two:
        // the tempo whose beats are all strong is the right one.
        let faster = bpm * 1.5;
        let bpm = if faster <= HIGHEST && strong(&peaks, step(faster)) > 1.15 * strong(&peaks, step(bpm)) { faster } else { bpm };
        Some((bpm, peaks))
    }
}

/// How much starts on each beat, `step` looks apart. Looked at eight beats at a time, as a tempo is never quite even.
fn strong(peaks: &[f32], step: f32) -> f32 {
    let (mut on, mut beats) = (0.0, 0);
    for part in peaks.chunks_exact((8.0 * step) as usize) {
        let near = |x: f32| {
            let i = x as usize;
            part[i.saturating_sub(2)..(i + 3).min(part.len())].iter().fold(0.0f32, |a, b| a.max(*b))
        };
        let sum = |start: usize| (0..8).map(|k| near(start as f32 + k as f32 * step)).sum::<f32>();
        on += (0..step as usize).map(sum).fold(0.0, f32::max);
        beats += 8;
    }
    on / beats.max(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 44_100;

    /// Noise from -1 to 1, always the same.
    fn noise(seed: &mut u32) -> f32 {
        *seed ^= *seed << 13;
        *seed ^= *seed >> 17;
        *seed ^= *seed << 5;
        *seed as f32 / u32::MAX as f32 * 2.0 - 1.0
    }

    /// Drums in four: kick on 1 and 3, snare on 2 and 4, a hat on every half beat, over a chord.
    fn drums(bpm: f32, secs: f32) -> Vec<f32> {
        let beat = 60.0 / bpm;
        let mut seed = 7;
        (0..(secs * RATE as f32) as usize)
            .flat_map(|i| {
                let t = i as f32 / RATE as f32;
                let (n, since, hat) = ((t / beat) as usize, t % beat, t % (beat / 2.0));
                let x = noise(&mut seed);
                let hit =
                    if n % 2 == 0 { (since * 55.0 * std::f32::consts::TAU).sin() * (-since * 18.0).exp() } else { x * 0.6 * (-since * 22.0).exp() };
                let v = 0.6 * hit
                    + 0.12 * x * (-hat * 60.0).exp()
                    + 0.1 * (t * 220.0 * std::f32::consts::TAU).sin()
                    + 0.08 * (t * 277.0 * std::f32::consts::TAU).sin();
                [v, v]
            })
            .collect()
    }

    fn tempo(samples: &[f32], channels: u32) -> Option<u32> {
        let mut b = Beats::new(channels, RATE);
        samples.chunks(8192).for_each(|c| b.add(c));
        b.tempo()
    }

    /// Requirements: RP-111.
    #[test]
    fn the_tempo_of_drums_is_heard() {
        for bpm in [90.0, 98.0, 112.0, 120.0, 128.0, 142.0, 168.0] {
            let got = tempo(&drums(bpm, 40.0), 2).expect("a tempo") as f32;
            assert!((got - bpm).abs() <= 1.0, "{bpm}: {got}");
        }
        // slower: itself, or twice as fast
        let got = tempo(&drums(76.0, 40.0), 2).expect("a tempo") as f32;
        assert!((got - 76.0).abs() <= 1.0 || (got - 152.0).abs() <= 1.0, "76: {got}");
    }

    /// Drums on the beats told (s): kick and snare in turn, a hat between, and a chord that changes every fourth beat.
    fn played(beats: &[f32], bars: bool) -> Vec<f32> {
        let mut seed = 7;
        let secs = beats.last().unwrap() + 0.4;
        let mut k = 0;
        (0..(secs * RATE as f32) as usize)
            .flat_map(|i| {
                let t = i as f32 / RATE as f32;
                while k + 1 < beats.len() && beats[k + 1] <= t {
                    k += 1;
                }
                let x = noise(&mut seed);
                let since = t - beats[k];
                let half = beats.get(k + 1).map_or(1.0, |b| t - (beats[k] + b) / 2.0);
                let mut v = 0.0;
                if since >= 0.0 {
                    v += 0.6
                        * if k.is_multiple_of(2) {
                            (since * 55.0 * std::f32::consts::TAU).sin() * (-since * 18.0).exp()
                        } else {
                            x * 0.6 * (-since * 22.0).exp()
                        };
                    let root = if bars { [220.0, 174.6, 261.6, 196.0][k / 4 % 4] } else { 220.0 };
                    v += 0.1 * ((t * root * std::f32::consts::TAU).sin() + (t * root * 1.5 * std::f32::consts::TAU).sin());
                }
                if half >= 0.0 {
                    v += 0.12 * x * (-half * 60.0).exp();
                }
                [v, v]
            })
            .collect()
    }

    fn grid(samples: &[f32], tagged: Option<u32>) -> Option<Arc<Grid>> {
        let mut b = Beats::new(2, RATE);
        samples.chunks(8192).for_each(|c| b.add(c));
        b.grid(tagged)
    }

    /// How far each beat played is from the nearest one found, ms: the most, without the first and last four.
    fn off(beats: &[f32], g: &Grid) -> f32 {
        beats[4..beats.len() - 4].iter().map(|b| g.beats.iter().map(|f| (*f as f32 - b * 1000.0).abs()).fold(f32::MAX, f32::min)).fold(0.0, f32::max)
    }

    /// Requirements: RP-135.
    #[test]
    fn the_beats_are_where_they_are_played() {
        for (bpm, start) in [(90.0, 0.0), (118.0, 1.37), (128.0, 0.21), (142.0, 3.9), (168.0, 0.5)] {
            let beats: Vec<f32> = (0..(40.0 * bpm / 60.0) as usize).map(|i| start + i as f32 * 60.0 / bpm).collect();
            let g = grid(&played(&beats, true), None).expect("beats");
            assert!(off(&beats, &g) <= 8.0, "{bpm}: {} ms off", off(&beats, &g));
            let first = g.from((beats[8] * 1000.0) as u64 - 100);
            assert_eq!((g.every, g.place(first)), (4, 0), "{bpm}: the bar begins with beat 8");
        }
    }

    /// Requirements: RP-135.
    #[test]
    fn a_drummer_who_drifts_is_followed() {
        // from 120 to 126 and back over a minute, each beat up to 8 ms early or late
        let mut seed = 5;
        let (mut t, mut beats) = (0.6, Vec::new());
        while t < 60.0 {
            beats.push(t + noise(&mut seed) * 0.008);
            t += 60.0 / (123.0 - 3.0 * (t / 60.0 * std::f32::consts::TAU).cos());
        }
        let g = grid(&played(&beats, false), None).expect("beats");
        assert!(off(&beats, &g) <= 18.0, "{} ms off", off(&beats, &g));
        assert_eq!(
            (g.every, g.place(g.from((beats[8] * 1000.0) as u64 - 100))),
            (2, 0),
            "the bass drum is on each second beat; which of them begins the bar cannot be told"
        );
    }

    /// Requirements: RP-135.
    #[test]
    fn a_tag_says_which_of_a_tempo_and_its_double_is_meant() {
        let beats: Vec<f32> = (0..50).map(|i| i as f32 * 60.0 / 76.0).collect();
        let x = played(&beats, true);
        let step = |g: &Grid| (g.beats[20] - g.beats[10]) as f32 / 10.0;
        let g = grid(&x, Some(76)).expect("beats");
        assert!((step(&g) - 789.5).abs() < 3.0, "{}", step(&g));
        assert!(off(&beats, &g) <= 10.0, "{} ms off", off(&beats, &g));
        // without it either will do: the beats are on beats
        let g = grid(&x, None).expect("beats");
        assert!(off(&beats, &g) <= 10.0, "{} ms off", off(&beats, &g));
    }

    /// Not a check: the kit's sample songs (`packaging/kit/samples.py DIR`), whose tempo and bars are known.
    /// `KIT=DIR/music cargo test -p ovdj-engine --lib --features server,sound the_kits_songs -- --ignored --nocapture`
    #[test]
    #[ignore = "needs the kit's songs"]
    fn the_kits_songs() {
        let dir = std::path::PathBuf::from(std::env::var("KIT").expect("KIT"));
        for (song, bpm, intro) in [
            ("goals/red-light", 138.0, 4),
            ("goals/top-shelf", 146.0, 4),
            ("away/quiet-bench", 96.0, 1),
            ("penalty/two-minutes", 112.0, 2),
            ("powerplay/one-man-up", 128.0, 2),
            ("break/blue-line", 120.0, 0),
            ("break/fresh-ice", 126.0, 0),
            ("break/line-change", 118.0, 0),
            ("intermission/zamboni", 92.0, 2),
            ("intermission/warm-coffee", 84.0, 2),
        ] {
            use rodio::Source;
            let dec = rodio::Decoder::try_from(std::fs::File::open(dir.join(format!("{song}.flac"))).unwrap()).unwrap();
            let mut b = Beats::new(dec.channels().get().into(), dec.sample_rate().get());
            let x: Vec<f32> = dec.collect();
            let t = std::time::Instant::now();
            x.chunks(8192).for_each(|c| b.add(c));
            let read = t.elapsed();
            let g = b.grid(None);
            let Some(g) = g else {
                println!("{song}: no beats, tempo {:?}", b.tempo());
                continue;
            };
            let beats: Vec<f32> = ((intro * 4 + 1)..(intro * 4 + 28)).map(|i| i as f32 * 60.0 / bpm).collect();
            let bar = g.place(g.from((beats[3] * 1000.0) as u64 - 100));
            println!(
                "{song}: {bpm}, found {:?}; at most {:.0} ms off; begins every {} at {bar} (0 is right); read in {read:?}, beats in {:?}",
                b.tempo(),
                off(&beats, &g),
                g.every,
                t.elapsed() - read
            );
        }
    }

    /// Requirements: RP-111, RP-135.
    #[test]
    fn a_song_without_a_beat_has_no_tempo() {
        let mut seed = 3;
        let hiss: Vec<f32> = (0..RATE * 30).map(|_| noise(&mut seed) * 0.3).collect();
        assert_eq!(tempo(&hiss, 1), None, "noise");
        assert_eq!(grid(&hiss, Some(120)), None, "noise, whatever its tag says");
        let tone: Vec<f32> = (0..RATE * 30).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
        assert_eq!(tempo(&tone, 1), None, "one tone");
        assert_eq!(tempo(&vec![0.0; RATE as usize * 30], 1), None, "silence");
        assert_eq!(tempo(&drums(120.0, 5.0), 2), None, "too short to say");
    }
}
