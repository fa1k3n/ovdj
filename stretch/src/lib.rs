//! A song played faster or slower without changing its pitch (#220), so that its beats fall on another song's.
//!
//! [`Warp`] is told where each moment of the song is to be heard ([`Knot`]); between two of them it goes evenly, and after
//! the last one the song goes on as it is, sample by sample, and costs nothing more. The stretching is Signalsmith Stretch;
//! why that one, and what it costs, is in `design/hand-over.md`.

use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

unsafe extern "C" {
    fn ovdj_stretch_new(channels: i32, rate: f32) -> *mut c_void;
    fn ovdj_stretch_free(s: *mut c_void);
    fn ovdj_stretch_in(s: *const c_void) -> i32;
    fn ovdj_stretch_out(s: *const c_void) -> i32;
    fn ovdj_stretch_block(s: *const c_void) -> i32;
    fn ovdj_stretch_seek(s: *mut c_void, input: *const f32, frames: i32, speed: f64);
    fn ovdj_stretch_process(s: *mut c_void, input: *const f32, frames: i32, out: *mut f32, wanted: i32);
}

/// Signalsmith Stretch: frames, their channels side by side.
struct Stretcher {
    it: *mut c_void,
    channels: usize,
}

// SAFETY: it is used by whoever owns it, one at a time, and keeps nothing of the thread it was made on.
unsafe impl Send for Stretcher {}

impl Stretcher {
    fn new(channels: u16, rate: u32) -> Stretcher {
        // SAFETY: makes an object of its own; freed in `drop`.
        Stretcher { it: unsafe { ovdj_stretch_new(channels.into(), rate as f32) }, channels: channels.into() }
    }
    /// How far the middle of what it works on is behind what went in, and what comes out behind that; and what `seek` wants.
    fn sizes(&self) -> (usize, usize, usize) {
        // SAFETY: only reads the object.
        unsafe { (ovdj_stretch_in(self.it) as usize, ovdj_stretch_out(self.it) as usize, ovdj_stretch_block(self.it) as usize) }
    }
    fn seek(&mut self, before: &[f32], speed: f64) {
        // SAFETY: the slice holds as many frames as told, and is only read, during the call.
        unsafe { ovdj_stretch_seek(self.it, before.as_ptr(), (before.len() / self.channels) as i32, speed) }
    }
    fn process(&mut self, input: &[f32], out: &mut [f32]) {
        let (i, o) = ((input.len() / self.channels) as i32, (out.len() / self.channels) as i32);
        // SAFETY: both slices hold as many frames as told; the input is only read, during the call.
        unsafe { ovdj_stretch_process(self.it, input.as_ptr(), i, out.as_mut_ptr(), o) }
    }
}

impl Drop for Stretcher {
    fn drop(&mut self) {
        // SAFETY: made in `new`, freed once.
        unsafe { ovdj_stretch_free(self.it) }
    }
}

/// The song's frame `song` is heard at frame `heard`, both counted from where the song comes in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knot {
    pub heard: u64,
    pub song: u64,
}

/// The frames made at a time.
const PART: usize = 128;
/// How long the stretched sound goes over into the song itself, ms.
const SEAM: usize = 40;

/// A song whose moments are heard when its knots say.
pub struct Warp<I> {
    song: I,
    channels: usize,
    knots: Vec<Knot>,
    stretcher: Option<Stretcher>,
    /// What came from the song: from frame `first`, as far as the stretcher has read it.
    read: VecDeque<f32>,
    first: u64,
    /// The song has no more; how many frames it had.
    end: Option<u64>,
    /// The frames the stretcher made, and those that are to be thrown away first: its delay.
    made: u64,
    delay: usize,
    ready: VecDeque<f32>,
    input: Vec<f32>,
    out: Vec<f32>,
    /// The frames heard, and the samples of the next one given.
    heard: u64,
    part: usize,
    seam: u64,
    ahead: Arc<AtomicI64>,
}

impl<I: Iterator<Item = f32>> Warp<I> {
    /// `song` begins `before` frames before it comes in: what is before is not heard, but the stretcher needs it for a clean start
    /// ([`Warp::before`] says how much). The knots go up; the first is where the song comes in, 0 and 0.
    pub fn new(mut song: I, channels: u16, rate: u32, before: u64, knots: Vec<Knot>) -> Warp<I> {
        let mut stretcher = Stretcher::new(channels, rate);
        let ch = channels as usize;
        let (behind, delay, block) = stretcher.sizes();
        let mut read = VecDeque::with_capacity((rate as usize) * ch);
        let lead: Vec<f32> = song.by_ref().take(before as usize * ch).collect();
        read.extend(song.by_ref().take(behind * ch));
        let whole = read.len() / ch;
        let end = (whole < behind).then_some(whole as u64);
        read.resize(behind * ch, 0.0);
        let mut start = lead;
        start.extend(read.iter());
        let from = (start.len() / ch).saturating_sub(block) * ch;
        let seam = (SEAM * rate as usize / 1000) as u64;
        let mut w = Warp {
            song,
            channels: ch,
            knots,
            stretcher: None,
            read,
            first: 0,
            end,
            made: 0,
            delay,
            ready: VecDeque::with_capacity((delay + 2 * PART) * ch),
            input: Vec::with_capacity(4 * PART * ch),
            out: vec![0.0; PART * ch],
            heard: 0,
            part: 0,
            seam,
            ahead: Arc::default(),
        };
        stretcher.seek(&start[from..], w.place(PART as u64) / PART as f64);
        w.stretcher = Some(stretcher);
        // Its delay is worked off here, not while the music plays.
        while w.ready.len() < PART * ch {
            w.make(behind as u64);
        }
        w
    }

    /// How many frames before its start the song should be given from, for a clean start.
    pub fn before(channels: u16, rate: u32) -> u64 {
        let (behind, _, block) = Stretcher::new(channels, rate).sizes();
        (block - behind) as u64
    }

    /// How many frames further the song is than what was heard of it: less than none when it is played slower.
    pub fn ahead(&self) -> Arc<AtomicI64> {
        self.ahead.clone()
    }

    /// The song's frame at frame `heard`.
    fn place(&self, heard: u64) -> f64 {
        let i = self.knots.partition_point(|k| k.heard <= heard);
        let Some(a) = i.checked_sub(1).map(|i| self.knots[i]) else { return heard as f64 };
        let on = (heard - a.heard) as f64;
        match self.knots.get(i) {
            Some(b) => a.song as f64 + on * (b.song - a.song) as f64 / (b.heard - a.heard) as f64,
            None => a.song as f64 + on,
        }
    }

    fn over(&self) -> u64 {
        self.knots.last().map_or(0, |k| k.heard)
    }

    /// One more part from the stretcher, which works `behind` frames behind what it reads.
    fn make(&mut self, behind: u64) {
        let ch = self.channels;
        let from = self.place(self.made).round() as u64 + behind;
        let to = self.place(self.made + PART as u64).round() as u64 + behind;
        self.input.clear();
        for i in from..to {
            for c in 0..ch {
                let at = (i - self.first) as usize * ch + c;
                if at >= self.read.len() {
                    let x = if self.end.is_some() { None } else { self.song.next() };
                    if x.is_none() && self.end.is_none() {
                        self.end = Some(i);
                    }
                    self.read.push_back(x.unwrap_or(0.0));
                }
                self.input.push(self.read[at]);
            }
        }
        let Some(s) = &mut self.stretcher else { return };
        s.process(&self.input, &mut self.out);
        self.made += PART as u64;
        let gone = self.delay.min(PART);
        self.delay -= gone;
        self.ready.extend(&self.out[gone * ch..]);
    }

    /// What was read before frame `to` is not needed any more.
    fn forget(&mut self, to: u64) {
        let n = ((to.saturating_sub(self.first)) as usize * self.channels).min(self.read.len());
        self.read.drain(..n);
        self.first += (n / self.channels) as u64;
    }
}

impl<I: Iterator<Item = f32>> Iterator for Warp<I> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let (ch, over) = (self.channels, self.over());
        if self.stretcher.is_none() {
            // The song as it is: first what was read of it ahead.
            return self.read.pop_front().or_else(|| if self.end.is_some() { None } else { self.song.next() });
        }
        if self.part == 0 {
            let at = self.place(self.heard);
            if self.end.is_some_and(|e| at >= e as f64) {
                return None;
            }
            self.ahead.store(at as i64 - self.heard as i64, Ordering::Relaxed);
            if self.ready.len() < ch {
                let behind = self.stretcher.as_ref().map_or(0, |s| s.sizes().0 as u64);
                self.make(behind);
            }
            if self.heard.is_multiple_of(PART as u64) {
                self.forget(at as u64);
            }
        }
        let mut x = self.ready.pop_front().unwrap_or(0.0);
        if self.heard >= over {
            // The stretched sound and the song are at the same place now: over into the song.
            let t = (self.heard - over) as f32 / self.seam as f32 * std::f32::consts::FRAC_PI_2;
            let at = (self.place(self.heard) as u64 - self.first) as usize * ch + self.part;
            x = x * t.cos() + self.read.get(at).copied().unwrap_or(0.0) * t.sin();
        }
        self.part += 1;
        if self.part == ch {
            self.part = 0;
            self.heard += 1;
            if self.heard >= over + self.seam {
                let to = self.place(self.heard) as u64;
                self.forget(to);
                if let Some(e) = self.end {
                    self.read.truncate((e.saturating_sub(self.first)) as usize * ch);
                }
                self.stretcher = None;
                self.ready = VecDeque::new();
            }
        }
        Some(x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// A short burst on every beat (frames), louder than the chord under it.
    fn song(beats: &[u64], frames: u64) -> Vec<f32> {
        let mut out = Vec::with_capacity(frames as usize * 2);
        let (mut next, mut seed) = (0, 9u32);
        for i in 0..frames {
            while next + 1 < beats.len() && beats[next + 1] <= i {
                next += 1;
            }
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed >> 8) as f32 / (1 << 23) as f32 - 1.0;
            let hit = if beats[next] <= i { noise * (-((i - beats[next]) as f32) / 700.0).exp() } else { 0.0 };
            let t = i as f32 / RATE as f32 * std::f32::consts::TAU;
            let chord = 0.05 * ((220.0 * t).sin() + (277.2 * t).sin());
            out.extend([0.6 * hit + chord, 0.5 * hit + chord]);
        }
        out
    }

    /// Where the left side rises most near frame `at`, by ms: how far from it, ms.
    fn off(x: &[f32], at: u64) -> f32 {
        let ms = (RATE / 1000) as usize;
        let level = |i: i64| -> f32 {
            let a = (at as i64 + i * ms as i64) as usize;
            // what changes from sample to sample: the noise, not the chord
            (a..a + ms).map(|f| (x[2 * f] - x[2 * f - 2]).powi(2)).sum::<f32>().sqrt()
        };
        (-30..30).max_by(|a, b| (level(*a) - level(*a - 2)).total_cmp(&(level(*b) - level(*b - 2)))).unwrap() as f32
    }

    /// Beats `step` frames apart, heard `wanted` frames apart, and then easing back to its own over as many.
    fn knots(step: u64, wanted: u64, n: u64) -> Vec<Knot> {
        let mut k: Vec<Knot> = (0..=n).map(|i| Knot { heard: i * wanted, song: i * step }).collect();
        for i in 1..=n {
            let len = wanted as f64 + (step as f64 - wanted as f64) * i as f64 / n as f64;
            let last = *k.last().unwrap();
            k.push(Knot { heard: last.heard + len as u64, song: last.song + step });
        }
        k
    }

    fn warp(x: &[f32], start: u64, knots: Vec<Knot>) -> Warp<impl Iterator<Item = f32>> {
        let before = Warp::<std::vec::IntoIter<f32>>::before(2, RATE).min(start);
        Warp::new(x[(start - before) as usize * 2..].iter().copied(), 2, RATE, before, knots)
    }

    /// Requirements: RP-134.
    #[test]
    fn every_beat_is_heard_when_told() {
        // 125 a minute, heard at 115.7 and at 135
        let step = 23_040;
        let beats: Vec<u64> = (0..60).map(|i| i * step).collect();
        let x = song(&beats, 60 * step);
        for wanted in [step * 108 / 100, step * 100 / 108] {
            let k = knots(step, wanted, 8);
            let y: Vec<f32> = warp(&x, 4 * step, k.clone()).take(30 * step as usize * 2).collect();
            for k in &k[1..] {
                assert!(off(&y, k.heard).abs() <= 2.0, "beats of {wanted}: {} ms off at {}", off(&y, k.heard), k.heard);
            }
        }
    }

    /// Requirements: RP-134.
    #[test]
    fn after_the_last_beat_the_song_is_itself() {
        let step = 23_040;
        let beats: Vec<u64> = (0..40).map(|i| i * step).collect();
        let x = song(&beats, 40 * step);
        let k = knots(step, step * 105 / 100, 4);
        let last = *k.last().unwrap();
        let mut w = warp(&x, 0, k);
        let ahead = w.ahead();
        let y: Vec<f32> = w.by_ref().collect();
        let from = (last.heard + RATE as u64 / 10) as usize * 2;
        let song = (last.song + RATE as u64 / 10) as usize * 2;
        assert_eq!(y[from..], x[song..], "the same samples, to the last one");
        assert_eq!(ahead.load(Ordering::Relaxed), last.song as i64 - last.heard as i64);
    }

    /// Requirements: RP-134.
    #[test]
    fn it_is_as_loud_all_through() {
        let step = 24_000;
        let t = |i: usize| (i / 2) as f32 / RATE as f32 * std::f32::consts::TAU;
        let x: Vec<f32> = (0..20 * step as usize * 2).map(|i| 0.2 * ((220.0 * t(i)).sin() + (330.0 * t(i)).sin() + (523.0 * t(i)).sin())).collect();
        let k = knots(step, step * 106 / 100, 4);
        let over = k.last().unwrap().heard as usize;
        let y: Vec<f32> = warp(&x, step, k).take((over + RATE as usize) * 2).collect();
        let level = |v: &[f32]| 10.0 * (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).log10();
        let was = level(&x);
        for (i, part) in y.as_chunks::<{ RATE as usize / 25 * 2 }>().0.iter().enumerate() {
            assert!((level(part) - was).abs() < 3.0, "{} dB after {} ms (the seam is at {} ms)", level(part) - was, i * 40, over / 48);
        }
    }

    /// Requirements: RP-134.
    #[test]
    fn a_song_that_ends_while_it_is_stretched_ends() {
        let step = 24_000;
        let x = song(&[0, step, 2 * step], 3 * step);
        let y = warp(&x, 0, knots(step, step * 107 / 100, 8)).count() as u64 / 2;
        assert!(y.abs_diff(3 * step * 107 / 100) < 500, "{y}");
        assert_eq!(warp(&x[..200], 0, knots(step, step, 2)).count(), 200);
    }
}
