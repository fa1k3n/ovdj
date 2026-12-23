//! Between the network and the sound card: packets come unevenly and by the server's clock, the card takes samples by its own.
//! [`Buffer`] holds about [`TARGET`] ms. Dry, it goes silent and waits for that much again; too full, it leaves out the oldest;
//! and it plays a trace faster or slower than it gets, so that the two clocks seldom come to either.

use std::collections::VecDeque;

pub const RATE: f64 = 48_000.0;
/// What it waits for before it plays, ms. Being late does not matter for listening ahead, a gap does.
pub const TARGET: f64 = 100.0;
/// More than this, ms, and it goes back to [`TARGET`].
pub const MOST: f64 = 300.0;
/// The most its speed is changed for the clocks: a 300th of a semitone or so, for nobody to hear.
const PULL: f64 = 0.002;
/// From sound to silence and back, frames.
const RAMP: f32 = 480.0;

type Frame = [f32; 2];

pub struct Buffer {
    q: VecDeque<Frame>,
    /// Where between the second and the third frame of `last` it is.
    at: f64,
    /// Four frames to draw a curve through.
    last: [Frame; 4],
    playing: bool,
    /// Going silent, to leave out what is too old.
    late: bool,
    /// It is over: to silence, and no more.
    closed: bool,
    gain: f32,
    /// The loudest since it was last asked.
    peak: f32,
    /// Its level over the last seconds, frames: what the speed goes by.
    level: f64,
}

impl Default for Buffer {
    fn default() -> Self {
        Buffer { q: VecDeque::new(), at: 0.0, last: [[0.0; 2]; 4], playing: false, late: false, closed: false, gain: 0.0, peak: 0.0, level: 0.0 }
    }
}

fn frames(ms: f64) -> f64 {
    ms * RATE / 1000.0
}

impl Buffer {
    /// Samples that came, both sides in turn.
    pub fn push(&mut self, pcm: &[f32]) {
        self.q.extend(pcm.as_chunks::<2>().0);
        // nobody takes them (the output is away): not a store for later
        let most = frames(MOST * 2.0) as usize;
        if self.q.len() > most {
            self.q.drain(..self.q.len() - most);
        }
    }

    pub fn close(&mut self) {
        self.closed = true;
    }

    /// What it holds, ms.
    pub fn holds(&self) -> f64 {
        self.q.len() as f64 * 1000.0 / RATE
    }

    pub fn take_peak(&mut self) -> f32 {
        std::mem::take(&mut self.peak)
    }

    /// The next frame for a card of `rate` frames a second.
    pub fn next(&mut self, rate: f64) -> Frame {
        let has = self.q.len() as f64;
        if !self.playing && has >= frames(TARGET) {
            self.playing = true;
            self.level = has;
        }
        if self.playing && has > frames(MOST) {
            self.late = true;
        }
        if self.late && self.gain == 0.0 {
            self.q.drain(..self.q.len().saturating_sub(frames(TARGET) as usize));
            self.level = self.q.len() as f64;
            self.late = false;
        }
        if self.playing {
            self.level += (has - self.level) / (rate * 2.0);
            let pull = ((self.level - frames(TARGET)) / frames(TARGET)).clamp(-1.0, 1.0) * PULL;
            self.at += RATE / rate * (1.0 + pull);
            while self.at >= 1.0 {
                self.at -= 1.0;
                let new = self.q.pop_front().unwrap_or_else(|| {
                    self.playing = false;
                    // from where it was, towards silence, under the ramp
                    self.last[3].map(|x| x * 0.99)
                });
                self.last = [self.last[1], self.last[2], self.last[3], new];
            }
        } else {
            self.last[3] = self.last[3].map(|x| if x.abs() < 1e-6 { 0.0 } else { x * 0.99 });
            self.last = [self.last[1], self.last[2], self.last[3], self.last[3]];
        }
        let to = if self.playing && !self.late && !self.closed { 1.0 } else { 0.0 };
        self.gain = if self.gain < to { (self.gain + 1.0 / RAMP).min(to) } else { (self.gain - 1.0 / RAMP).max(to) };
        let t = self.at as f32;
        let [a, b, c, d] = self.last;
        // Catmull-Rom: exact on the frames, smooth between them
        let y = std::array::from_fn(|i| {
            let (a, b, c, d) = (a[i], b[i], c[i], d[i]);
            (b + 0.5 * t * (c - a + t * (2.0 * a - 5.0 * b + 4.0 * c - d + t * (3.0 * (b - c) + d - a)))) * self.gain
        });
        self.peak = self.peak.max(y[0].abs()).max(y[1].abs());
        y
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 330 Hz tone in packets of 20 ms, and a card with a clock of its own; packets `lost` never come. What the card
    /// plays, and the most the buffer held in the second half, ms.
    fn play(rate: f64, clock: f64, secs: f64, lost: impl Fn(usize) -> bool) -> (Vec<f32>, f64) {
        let mut b = Buffer::default();
        let (mut out, mut sent, mut most) = (Vec::new(), 0usize, 0f64);
        for i in 0..(secs * rate) as usize {
            let now = i as f64 / (rate * clock);
            while (sent as f64) * 0.02 <= now {
                if !lost(sent) {
                    let pcm: Vec<f32> = (0..960)
                        .map(|k| ((sent * 960 + k) as f64 / RATE * 330.0 * std::f64::consts::TAU).sin() as f32 * 0.5)
                        .flat_map(|x| [x, -x])
                        .collect();
                    b.push(&pcm);
                }
                sent += 1;
            }
            let y = b.next(rate);
            assert!((y[0] + y[1]).abs() < 1e-6, "the sides stay where they belong");
            out.push(y[0]);
            if i as f64 > secs * rate / 2.0 {
                most = most.max(b.holds());
            }
        }
        (out, most)
    }

    /// The largest step from one frame to the next: the tone's own is 0.5 × 2π × 330 / rate.
    fn step(out: &[f32]) -> f32 {
        out.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
    }

    /// Requirements: DC-94.
    #[test]
    fn it_plays_smoothly_whatever_the_cards_rate_and_clock() {
        for (rate, clock) in [(48_000.0, 1.0), (44_100.0, 1.0), (96_000.0, 1.0), (48_000.0, 1.0003), (48_000.0, 0.9997)] {
            let (out, most) = play(rate, clock, 30.0, |_| false);
            let own = (0.5 * std::f64::consts::TAU * 330.0 / rate) as f32;
            assert!(step(&out) < own * 1.05, "{rate} {clock}: a step of {} (the tone's is {own})", step(&out));
            // never dry after the start: every period is as loud
            let from = rate as usize;
            for w in out[from..].chunks_exact(rate as usize / 100) {
                let p = w.iter().fold(0f32, |m, x| m.max(x.abs()));
                assert!(p > 0.49, "{rate} {clock}: {p}");
            }
            assert!(most < 160.0, "{rate} {clock}: {most} ms");
        }
    }

    /// Requirements: DC-94.
    #[test]
    fn a_gap_is_a_silence_and_not_a_crack() {
        // half a second does not come
        let (out, most) = play(48_000.0, 1.0, 6.0, |n| (100..125).contains(&n));
        assert!(step(&out) < 0.03, "a step of {}", step(&out));
        assert!(out[48_000 * 9 / 4..48_000 * 5 / 2].iter().all(|x| *x == 0.0), "silent in the gap");
        let end = out[out.len() - 4800..].iter().fold(0f32, |m, x| m.max(x.abs()));
        assert!(end > 0.49 && most < 160.0, "and it goes on: {end}, {most} ms");
    }

    /// Requirements: DC-94.
    #[test]
    fn the_end_is_no_crack() {
        let mut b = Buffer::default();
        b.push(&vec![0.5; 48_000 / 5 * 2]);
        let mut out: Vec<f32> = (0..2_000).map(|_| b.next(48_000.0)[0]).collect();
        b.close();
        out.extend((0..1_000).map(|_| b.next(48_000.0)[0]));
        assert!(out[1_999] == 0.5 && out[2_999] == 0.0 && step(&out) < 0.01);
    }

    /// Requirements: DC-94.
    #[test]
    fn a_heap_that_comes_at_once_is_left_out() {
        let mut b = Buffer::default();
        b.push(&vec![0.5; 48_000 * 2]);
        assert!(b.holds() <= MOST * 2.0);
        let out: Vec<f32> = (0..4800).map(|_| b.next(48_000.0)[0]).collect();
        assert!(b.holds() <= TARGET + 1.0, "{} ms", b.holds());
        assert!(step(&out) < 0.03);
    }
}
