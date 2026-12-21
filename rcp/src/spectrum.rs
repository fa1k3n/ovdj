//! What a channel sounds like now, for the screens to draw (`SUBSCRIBE SPECTRUM`): the level of [`BANDS`] bands from
//! 45 Hz to 9 kHz, [`EVERY`] ms apart, from the samples on their way to the outputs. It is after the volumes and the
//! fades, so a crossfade and ANNOUNCE show, and the same for a file and for Spotify.

use std::f32::consts::PI;

pub const BANDS: usize = 56;
/// How often a row goes out, ms.
pub const EVERY: u64 = 40;
/// The samples in one look.
pub const N: usize = 2048;
const LOW: f32 = 45.0;
const HIGH: f32 = 9_000.0;

/// The sound of one voice, mono: the audio thread writes it in lumps, and [`Ear::next`] reads it evenly.
pub struct Ear {
    rate: u32,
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
        Ear { rate, ring: vec![0.0; (rate as usize).max(N * 2)], written: 0, read: 0, idle: 0, last: [0.0; BANDS] }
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
        self.read = to;
        let len = self.ring.len() as u64;
        Some((0..N as u64).map(|i| (to + i).checked_sub(N as u64).map_or(0.0, |k| self.ring[(k % len) as usize])).collect())
    }
}

/// The power in each band at the ear's next look. An output asks for sound in lumps, so a look with nothing new gives the
/// last again; after a few, the voice is paused or over.
pub fn listen(ear: &std::sync::Mutex<Ear>) -> [f32; BANDS] {
    let (samples, rate) = {
        let mut e = ear.lock().unwrap_or_else(|p| p.into_inner());
        match e.advance() {
            Some(s) => (s, e.rate),
            None => {
                e.idle += 1;
                return if e.idle > 4 { [0.0; BANDS] } else { e.last };
            }
        }
    };
    let p = power(&samples, rate);
    let mut e = ear.lock().unwrap_or_else(|p| p.into_inner());
    (e.idle, e.last) = (0, p);
    p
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
fn fft(re: &mut [f32], im: &mut [f32]) {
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
                    (0..3).map(|_| listen(&ear)).last().unwrap()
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
            assert!(peak(&listen(&ear)).1 > 0);
            read.push(ear.lock().unwrap().read);
        }
        assert_eq!(read, [1_920, 3_840, 4_800, 4_800]);
        assert!((0..5).map(|_| listen(&ear)).last().unwrap().iter().all(|p| *p == 0.0));
    }
}
