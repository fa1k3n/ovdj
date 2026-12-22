//! How fast a song goes (#134): its beats a minute, measured from the file's sound in the same reading as its loudness.
//! What starts (drums, chords) is a peak in how much each band grows from one look to the next; the tempo is the step at
//! which those peaks come back. A song goes as well at half or twice its tempo, and the one nearer 125 is taken: right for drums
//! from about 88 to 172, while a slower or faster song may be given twice or half its tempo.

use crate::spectrum::fft;

/// The samples in one look, and how many looks a second.
const N: usize = 1024;
const FPS: u32 = 100;
const BANDS: usize = 24;
const LOWEST: f32 = 60.0;
const HIGHEST: f32 = 200.0;
/// Under this the peaks come back no better than chance: no tempo.
const SURE: f32 = 0.12;
/// A shorter song has too few beats to count.
const SHORTEST: f32 = 8.0;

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
        }
    }

    /// The next samples, whole frames.
    pub fn add(&mut self, samples: &[f32]) {
        self.mono.extend(samples.chunks_exact(self.channels).map(|f| f.iter().sum::<f32>() / f.len() as f32));
        let mut at = 0;
        while at + N <= self.mono.len() {
            let mut re: Vec<f32> = self.mono[at..at + N].iter().zip(&self.window).map(|(x, w)| x * w).collect();
            let mut im = vec![0.0; N];
            fft(&mut re, &mut im);
            let mut grown = 0.0;
            for b in 0..BANDS {
                let bins = self.edges[b]..self.edges[b + 1].max(self.edges[b]);
                let sum: f32 = bins.map(|i| (re[i] * re[i] + im[i] * im[i]).sqrt()).sum();
                let level = (1.0 + 10.0 * sum).ln();
                grown += (level - self.last[b]).max(0.0);
                self.last[b] = level;
            }
            self.growth.push(grown);
            // hop is at most N for every rate up to 102 kHz; past that looks are further apart than long
            at += self.hop;
        }
        self.mono.drain(..at.min(self.mono.len()));
    }

    /// Beats a minute, whole; None for a song too short, or without a beat to find.
    pub fn tempo(&self) -> Option<u32> {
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
        (sure.max(score(rough)) >= SURE).then(|| bpm.round() as u32)
    }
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
        for bpm in [90.0, 98.0, 120.0, 128.0, 142.0, 168.0] {
            let got = tempo(&drums(bpm, 40.0), 2).expect("a tempo") as f32;
            assert!((got - bpm).abs() <= 1.0, "{bpm}: {got}");
        }
        // slower: itself, or twice as fast
        let got = tempo(&drums(76.0, 40.0), 2).expect("a tempo") as f32;
        assert!((got - 76.0).abs() <= 1.0 || (got - 152.0).abs() <= 1.0, "76: {got}");
    }

    /// Requirements: RP-111.
    #[test]
    fn a_song_without_a_beat_has_no_tempo() {
        let mut seed = 3;
        let hiss: Vec<f32> = (0..RATE * 30).map(|_| noise(&mut seed) * 0.3).collect();
        assert_eq!(tempo(&hiss, 1), None, "noise");
        let tone: Vec<f32> = (0..RATE * 30).map(|i| (i as f32 * 0.05).sin() * 0.3).collect();
        assert_eq!(tempo(&tone, 1), None, "one tone");
        assert_eq!(tempo(&vec![0.0; RATE as usize * 30], 1), None, "silence");
        assert_eq!(tempo(&drums(120.0, 5.0), 2), None, "too short to say");
    }
}
