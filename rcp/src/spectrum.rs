//! What a channel sounds like now, for the screens to draw (`SUBSCRIBE SPECTRUM`): the level of [`BANDS`] bands from
//! 45 Hz to 9 kHz, [`EVERY`] ms apart, from the samples on their way to the outputs. It is after the volumes and the
//! fades, so a crossfade and ANNOUNCE show, and the same for a file and for Spotify.
//!
//! With the bands goes how loud the channel is (#109): short-term loudness (the last 3 s, ITU-R BS.1770's K-weighting,
//! ungated) in LUFS, and the peak of the last look in dBFS. Spotify's sound is never measured (its rules): a voice
//! of Spotify is left out of both.

use std::f32::consts::PI;

pub const BANDS: usize = 56;
/// How often a row goes out, ms.
pub const EVERY: u64 = 40;
/// The samples in one look.
pub const N: usize = 2048;
const LOW: f32 = 45.0;
const HIGH: f32 = 9_000.0;

/// How many looks make the short-term loudness's 3 s.
pub const SHORT: usize = (3_000 / EVERY) as usize;

/// One filter of the K-weighting, direct form II transposed.
#[derive(Clone, Copy, Debug)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [f64; 2],
}

impl Biquad {
    fn run(&mut self, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
}

/// BS.1770's K-weighting at any rate: the head's high shelf, then the high pass (as libebur128 works them out).
fn k_weighting(rate: u32) -> [Biquad; 2] {
    let r = rate as f64;
    let (f0, g, q) = (1681.974450955533, 3.999843853973347, 0.7071752369554196);
    let k = (std::f64::consts::PI * f0 / r).tan();
    let vh = 10f64.powf(g / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad {
        b: [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0],
        z: [0.0; 2],
    };
    let (f0, q) = (38.13547087602444, 0.5003270373238773);
    let k = (std::f64::consts::PI * f0 / r).tan();
    let a0 = 1.0 + k / q + k * k;
    let pass = Biquad { b: [1.0, -2.0, 1.0], a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0], z: [0.0; 2] };
    [shelf, pass]
}

/// What one look heard of a voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub power: [f32; BANDS],
    /// The mean square of the new samples, K-weighted; None for a voice that is not measured (Spotify).
    pub energy: Option<f32>,
    /// The largest new sample, 0 to 1; None as `energy`.
    pub peak: Option<f32>,
}

/// LUFS from the mean K-weighted square of the mono sound (the mean of the sides): as for a song whose two sides are
/// the same. None below −70, where BS.1770 hears nothing.
pub fn lufs(energy: f32) -> Option<f32> {
    let l = -0.691 + 10.0 * (2.0 * energy as f64).log10();
    (energy > 0.0 && l > -70.0).then_some(l as f32)
}

/// The sound of one voice, mono: the audio thread writes it in lumps, and [`Ear::next`] reads it evenly.
pub struct Ear {
    rate: u32,
    /// Its loudness and peaks are measured: not for Spotify.
    pub measured: bool,
    k: [Biquad; 2],
    /// The new samples of the last look.
    fresh: usize,
    /// The last second.
    ring: Vec<f32>,
    /// Samples written and read since the start.
    written: u64,
    read: u64,
    /// Looks in a row with nothing new.
    idle: u32,
    last: [f32; BANDS],
}

impl Ear {
    pub fn new(rate: u32) -> Ear {
        Ear {
            rate,
            measured: true,
            k: k_weighting(rate),
            fresh: 0,
            ring: vec![0.0; (rate as usize).max(N * 2)],
            written: 0,
            read: 0,
            idle: 0,
            last: [0.0; BANDS],
        }
    }

    /// Whole frames of `channels` samples.
    pub fn write(&mut self, frames: &[f32], channels: usize) {
        let len = self.ring.len() as u64;
        for f in frames.chunks_exact(channels.max(1)) {
            self.ring[(self.written % len) as usize] = f.iter().sum::<f32>() / f.len() as f32;
            self.written += 1;
        }
    }

    /// The samples of the next look, [`EVERY`] ms after the last one; None when nothing new was written.
    fn advance(&mut self) -> Option<Vec<f32>> {
        let step = self.rate as u64 * EVERY / 1000;
        let mut to = (self.read + step).min(self.written);
        // Far behind (it was not read for a while): near what sounds now.
        if self.written - to > self.rate as u64 / 4 {
            to = self.written - self.rate as u64 / 10;
        }
        if to == self.read {
            return None;
        }
        self.fresh = ((to - self.read) as usize).min(N);
        self.read = to;
        let len = self.ring.len() as u64;
        Some((0..N as u64).map(|i| (to + i).checked_sub(N as u64).map_or(0.0, |k| self.ring[(k % len) as usize])).collect())
    }
}

/// The power in each band at the ear's next look. An output asks for sound in lumps, so a look with nothing new gives the
/// last again; after a few, the voice is paused or over.
pub fn listen(ear: &std::sync::Mutex<Ear>) -> Look {
    let (samples, rate, measured) = {
        let mut e = ear.lock().unwrap_or_else(|p| p.into_inner());
        match e.advance() {
            Some(s) => (s, e.rate, e.measured),
            None => {
                e.idle += 1;
                let power = if e.idle > 4 { [0.0; BANDS] } else { e.last };
                // nothing new: silence for the loudness
                let none = e.measured.then_some(0.0);
                return Look { power, energy: none, peak: none };
            }
        }
    };
    let p = power(&samples, rate);
    let mut e = ear.lock().unwrap_or_else(|p| p.into_inner());
    (e.idle, e.last) = (0, p);
    let (mut energy, mut peak) = (None, None);
    if measured {
        let new = &samples[N - e.fresh..];
        let (mut sum, mut top) = (0.0f64, 0.0f32);
        for x in new {
            let w = e.k[0].run(*x as f64);
            let y = e.k[1].run(w);
            sum += y * y;
            top = top.max(x.abs());
        }
        energy = Some((sum / new.len().max(1) as f64) as f32);
        peak = Some(top);
    }
    Look { power: p, energy, peak }
}

/// The power in each band of `N` samples.
pub fn power(samples: &[f32], rate: u32) -> [f32; BANDS] {
    let mut re: Vec<f32> = samples.iter().enumerate().map(|(i, x)| x * (0.5 - 0.5 * (2.0 * PI * i as f32 / N as f32).cos())).collect();
    let mut im = vec![0.0; N];
    fft(&mut re, &mut im);
    let mag = |i: usize| (re[i] * re[i] + im[i] * im[i]).sqrt() * 2.0 / N as f32;
    let edge = |b: usize| LOW * (HIGH / LOW).powf(b as f32 / BANDS as f32) * N as f32 / rate as f32;
    std::array::from_fn(|b| {
        let (lo, hi) = (edge(b), edge(b + 1));
        let mid = (lo * hi).sqrt();
        let i = (mid as usize).min(N / 2 - 2);
        // Between two bins the bass bands would be steps.
        let v = mag(i) + (mag(i + 1) - mag(i)) * (mid - i as f32);
        let v = (i + 1..=(hi as usize).min(N / 2 - 1)).map(mag).fold(v, f32::max);
        v * v
    })
}

/// A band's level, 0 to 99. The higher bands are raised, as music falls off there.
pub fn level(band: usize, power: f32) -> u8 {
    let f = LOW * (HIGH / LOW).powf((band as f32 + 0.5) / BANDS as f32);
    let db = 10.0 * (power + 1e-12).log10() + 2.8 * (f / 1000.0 + 0.05).log2();
    ((db + 58.0) / 42.0 * 99.0).clamp(0.0, 99.0) as u8
}

/// In place, the length a power of two.
pub(crate) fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let half = len / 2;
        for k in 0..half {
            let (s, c) = (-2.0 * PI * k as f32 / len as f32).sin_cos();
            for a in (k..n).step_by(len) {
                let b = a + half;
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                re[a] += x;
                im[a] += y;
            }
        }
        len *= 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    fn tone(hz: f32, amp: f32, rate: u32, n: usize) -> Vec<f32> {
        (0..n).flat_map(|i| [amp * (2.0 * PI * hz * i as f32 / rate as f32).sin(); 2]).collect()
    }
    fn peak(p: &[f32; BANDS]) -> (usize, u8) {
        let b = (0..BANDS).max_by(|a, b| p[*a].total_cmp(&p[*b])).unwrap();
        (b, level(b, p[b]))
    }

    /// Requirements: RP-97.
    #[test]
    fn a_tone_stands_in_its_band_and_a_softer_one_is_lower() {
        for rate in [44_100, 48_000] {
            for hz in [60.0, 440.0, 5_000.0] {
                let band = ((hz / LOW).ln() / (HIGH / LOW).ln() * BANDS as f32) as usize;
                let at = |amp| {
                    let ear = Mutex::new(Ear::new(rate));
                    ear.lock().unwrap().write(&tone(hz, amp, rate, N * 2), 2);
                    (0..3).map(|_| listen(&ear).power).last().unwrap()
                };
                let (loud, soft) = (peak(&at(0.5)), peak(&at(0.05)));
                assert!(loud.0.abs_diff(band) <= 1, "{hz} Hz at {rate}: band {} not {band}", loud.0);
                assert!(loud.1 > soft.1 + 20 && soft.1 > 0, "{loud:?} {soft:?}");
            }
        }
        assert!(power(&[0.0; N], 48_000).iter().enumerate().all(|(b, p)| level(b, *p) == 0));
    }

    /// Requirements: RP-97.
    #[test]
    fn a_voice_that_is_not_asked_for_sound_goes_silent_and_lumps_are_read_evenly() {
        let ear = Mutex::new(Ear::new(48_000));
        // 100 ms at once: two looks of 40 ms and the rest
        ear.lock().unwrap().write(&tone(440.0, 0.5, 48_000, 4_800), 2);
        let mut read = Vec::new();
        for _ in 0..4 {
            assert!(peak(&listen(&ear).power).1 > 0);
            read.push(ear.lock().unwrap().read);
        }
        assert_eq!(read, [1_920, 3_840, 4_800, 4_800]);
        assert!((0..5).map(|_| listen(&ear).power).last().unwrap().iter().all(|p| *p == 0.0));
    }

    /// A 1 kHz tone at −23 dBFS on both sides is −23 LUFS (EBU Tech 3341, case 1), at either rate; its peak is its
    /// amplitude. Spotify's voice is not measured.
    /// Requirements: RP-107.
    #[test]
    fn a_tone_is_as_loud_as_bs_1770_says_and_spotify_is_not_measured() {
        for rate in [44_100, 48_000] {
            let amp = 10f32.powf(-23.0 / 20.0);
            let ear = Mutex::new(Ear::new(rate));
            // as an output asks: a look's worth at a time
            let all = tone(1_000.0, amp, rate, rate as usize * 3);
            let step = 2 * (rate as u64 * EVERY / 1000) as usize;
            let looks: Vec<Look> = all
                .chunks(step)
                .map(|c| {
                    ear.lock().unwrap().write(c, 2);
                    listen(&ear)
                })
                .collect();
            // past the filters' start
            let late = &looks[10..];
            let mean = late.iter().map(|l| l.energy.unwrap()).sum::<f32>() / late.len() as f32;
            let l = lufs(mean).unwrap();
            assert!((l + 23.0).abs() < 0.2, "{l} at {rate}");
            let p = late[0].peak.unwrap();
            assert!((p - amp).abs() < 0.01, "{p}");
        }
        assert_eq!(lufs(0.0), None);
        assert_eq!(lufs(1e-9), None, "below −70: nothing");
        let ear = Mutex::new(Ear::new(48_000));
        ear.lock().unwrap().measured = false;
        ear.lock().unwrap().write(&tone(1_000.0, 0.5, 48_000, 9_600), 2);
        let look = listen(&ear);
        assert_eq!((look.energy, look.peak), (None, None));
        assert!(peak(&look.power).1 > 0, "it is drawn still");
    }
}
