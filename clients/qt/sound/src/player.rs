//! A song from this computer's own disk on this computer's own output (#404), for when the box is gone. One at a time, from its start,
//! with nothing of the engine's (no lanes, no levels): it is to work when all else has failed.

use std::collections::VecDeque;
use std::fs::File;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ovdj_link::card::{self, Frame};
use rodio::{Decoder, Source};

use crate::{lock, null};

/// How much is decoded ahead, in the song's own samples.
const AHEAD: usize = 48_000;
/// A song that is stopped fades out over this many of the card's samples, so that it does not click.
const FADE: f32 = 9_600.0;

#[derive(Default)]
struct Song {
    waiting: VecDeque<Frame>,
    rate: f64,
    /// Between the first two that wait.
    at: f64,
    /// All is decoded.
    whole: bool,
    /// The last sample was given to the card.
    over: bool,
    stopping: bool,
    gain: f32,
    played: f64,
    error: String,
}

impl Song {
    fn next(&mut self, rate: f64) -> Frame {
        if self.over || self.rate == 0.0 {
            return [0.0; 2];
        }
        if self.stopping {
            self.gain -= 1.0 / FADE;
            if self.gain <= 0.0 {
                self.over = true;
                return [0.0; 2];
            }
        }
        let Some(&a) = self.waiting.front() else {
            self.over = self.whole;
            return [0.0; 2];
        };
        let b = self.waiting.get(1).copied().unwrap_or(a);
        let (t, g) = (self.at as f32, self.gain);
        self.at += self.rate / rate;
        while self.at >= 1.0 && self.waiting.pop_front().is_some() {
            self.at -= 1.0;
        }
        self.played += 1.0 / rate;
        [(a[0] + (b[0] - a[0]) * t) * g, (a[1] + (b[1] - a[1]) * t) * g]
    }
}

#[derive(Default)]
struct Shared {
    song: Mutex<Song>,
    dropped: AtomicBool,
}

impl Shared {
    fn over(&self) -> bool {
        self.dropped.load(Ordering::Relaxed) || lock(&self.song).over
    }
}

/// A song that plays, until it is dropped.
pub struct Player(Arc<Shared>);

/// Its C name.
pub type PsPlayer = Player;

impl Player {
    pub fn start(file: &str, output: &str) -> Player {
        let s = Arc::new(Shared { song: Mutex::new(Song { gain: 1.0, ..Song::default() }), ..Shared::default() });
        let (a, b, file, output) = (s.clone(), s.clone(), file.to_string(), output.to_string());
        let threads = [
            std::thread::Builder::new().name("decode".into()).spawn(move || {
                if let Err(e) = decode(&a, &file) {
                    let mut song = lock(&a.song);
                    (song.error, song.over) = (e, true);
                }
            }),
            std::thread::Builder::new().name("card".into()).spawn(move || {
                if let Err(e) = play(&b, &output) {
                    let mut song = lock(&b.song);
                    (song.error, song.over) = (e, true);
                }
            }),
        ];
        for t in threads {
            if let Err(e) = t {
                let mut song = lock(&s.song);
                (song.error, song.over) = (e.to_string(), true);
            }
        }
        Player(s)
    }

    /// Fades out; `status` says when it is over.
    pub fn stop(&self) {
        lock(&self.0.song).stopping = true;
    }

    pub fn status(&self) -> serde_json::Value {
        let song = lock(&self.0.song);
        serde_json::json!({"over": song.over, "played": song.played, "error": song.error})
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        self.0.dropped.store(true, Ordering::Relaxed);
    }
}

fn decode(s: &Shared, file: &str) -> Result<(), String> {
    let f = File::open(file).map_err(|e| e.to_string())?;
    let mut d = Decoder::try_from(f).map_err(|e| e.to_string())?;
    let (channels, rate) = (usize::from(d.channels().get()), d.sample_rate().get());
    lock(&s.song).rate = f64::from(rate);
    let mut some: Vec<Frame> = Vec::with_capacity(4096);
    loop {
        some.clear();
        while some.len() < 4096 {
            let Some(left) = d.next() else { break };
            // the third channel and on, of a film's sound, are left out
            let right = if channels > 1 { d.next().unwrap_or(left) } else { left };
            for _ in 2..channels {
                d.next();
            }
            some.push([left, right]);
        }
        let mut song = lock(&s.song);
        song.waiting.extend(&some);
        if some.len() < 4096 {
            song.whole = true;
            return Ok(());
        }
        while song.waiting.len() > AHEAD {
            drop(song);
            std::thread::sleep(Duration::from_millis(50));
            if s.over() {
                return Ok(());
            }
            song = lock(&s.song);
        }
    }
}

fn play(s: &Arc<Shared>, output: &str) -> Result<(), String> {
    if null() {
        let (t, mut done) = (Instant::now(), 0u64);
        while !s.over() {
            std::thread::sleep(Duration::from_millis(10));
            let due = t.elapsed().as_millis() as u64 * 48;
            let mut song = lock(&s.song);
            for _ in done..due {
                song.next(48_000.0);
            }
            done = due;
        }
        return Ok(());
    }
    let b = s.clone();
    let playing = card::play(output, None, move |rate, out| {
        let mut song = lock(&b.song);
        out.iter_mut().for_each(|f| *f = song.next(rate));
    })?;
    while !s.over() {
        if let Some(e) = playing.gone(Duration::from_millis(50)) {
            return Err(e);
        }
    }
    // what the card still holds is heard
    std::thread::sleep(Duration::from_millis(150));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(frames: usize) -> Song {
        Song { waiting: (0..frames).map(|i| [i as f32, -(i as f32)]).collect(), rate: 24_000.0, whole: true, gain: 1.0, ..Song::default() }
    }

    /// Requirements: DC-141.
    #[test]
    fn a_song_is_played_at_its_own_speed_to_its_end() {
        let mut s = song(4);
        let got: Vec<f32> = (0..6).map(|_| s.next(48_000.0)[0]).collect();
        assert_eq!(got, [0.0, 0.5, 1.0, 1.5, 2.0, 2.5]);
        assert!(!s.over);
        (0..4).for_each(|_| _ = s.next(48_000.0));
        assert!(s.over && s.next(48_000.0) == [0.0; 2]);
    }

    /// Requirements: DC-141.
    #[test]
    fn a_stop_fades_out_and_a_slow_disk_is_not_the_end() {
        let mut s = Song { waiting: vec![[1.0; 2]; 48_000].into(), ..song(0) };
        s.stopping = true;
        let first = s.next(48_000.0)[0];
        (0..4_800).for_each(|_| _ = s.next(48_000.0));
        let half = s.next(48_000.0)[0];
        assert!(first > 0.99 && (0.4..0.6).contains(&half), "{first} {half}");
        (0..4_800).for_each(|_| _ = s.next(48_000.0));
        assert!(s.over);
        let mut slow = Song { whole: false, ..song(0) };
        slow.next(48_000.0);
        assert!(!slow.over);
    }
}
