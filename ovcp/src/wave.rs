//! A file's waveform (#94): how loud it is along its length, for a screen to draw. The whole file is decoded, off the
//! server's threads, and what came out is kept until the file changes. Its cover too: the picture in the file.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use base64::Engine;
use rodio::{Decoder, Source};

use crate::door::{Done, JobOp};
use crate::handle::Shared;
use crate::media::MediaIndex;

/// How many bars a waveform has: more than a screen draws.
pub const BARS: usize = 600;

/// How long one step of what is kept is, ms: fine enough to see where a beat starts.
const STEP: u64 = 10;

/// A file's loudness, kept until the file changes.
pub struct Wave {
    /// The mean square of each `STEP`.
    steps: Vec<f32>,
    /// The loudest of the whole file's bars: 100, for a part too, so that parts can be drawn beside each other.
    most: f64,
}

impl Wave {
    pub fn read(path: &Path) -> Result<Wave, String> {
        let dec = Decoder::try_from(File::open(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        // By steps: the length is known only at the end. 11025 Hz has no whole number of samples in one: the steps are
        // counted from the start of the file, so that they do not drift.
        let (rate, channels) = (u64::from(dec.sample_rate().get()), u64::from(dec.channels().get()));
        let edge = |k: u64| (k * STEP * rate / 1000 * channels).max(k);
        let (mut steps, mut sum, mut n, mut from) = (Vec::new(), 0.0f64, 0u64, 0u64);
        for s in dec {
            sum += f64::from(s) * f64::from(s);
            n += 1;
            if n == edge(steps.len() as u64 + 1) {
                steps.push((sum / (n - from) as f64) as f32);
                (sum, from) = (0.0, n);
            }
        }
        if n > from {
            steps.push((sum / (n - from) as f64) as f32);
        }
        if steps.is_empty() {
            return Err("no sound in it".into());
        }
        let mut w = Wave { steps, most: 1.0 };
        w.most = w.rms(0.0, w.steps.len() as f64).into_iter().fold(f64::MIN_POSITIVE, f64::max);
        Ok(w)
    }

    /// The loudness (RMS) of `BARS` even parts between two places, in steps; 0 past the end.
    fn rms(&self, from: f64, to: f64) -> Vec<f64> {
        let at = |i: usize| from + (to - from) * i as f64 / BARS as f64;
        (0..BARS)
            .map(|i| {
                let (a, b) = (at(i) as usize, (at(i + 1).ceil() as usize).min(self.steps.len()));
                let of = self.steps.get(a..b.max(a + 1)).unwrap_or(&[]);
                (of.iter().map(|x| f64::from(*x)).sum::<f64>() / of.len().max(1) as f64).sqrt()
            })
            .collect()
    }

    /// `BARS` numbers, 0 to 100, along the whole file or from one ms to another.
    pub fn bars(&self, part: Option<(u64, u64)>) -> Vec<u8> {
        let (from, to) = part.map_or((0.0, self.steps.len() as f64), |(a, b)| (a as f64 / STEP as f64, b as f64 / STEP as f64));
        self.rms(from, to).iter().map(|b| (b / self.most * 100.0).round().min(100.0) as u8).collect()
    }
}

type Kept = HashMap<PathBuf, (Option<SystemTime>, Arc<Wave>)>;

/// Answer the hub's waveform jobs from the media folder's files, one at a time.
pub fn attach(s: &Shared, index: Arc<Mutex<MediaIndex>>) {
    let (shared, kept) = (s.clone(), Arc::new(Mutex::new(Kept::new())));
    s.set_waves(Arc::new(move |job| {
        let (s, index, kept) = (shared.clone(), index.clone(), kept.clone());
        tokio::spawn(async move {
            let (clip, part) = match job.op.clone() {
                JobOp::Waveform(clip, part) => (clip, part),
                JobOp::Thumbnail(clip) => {
                    let work = move || {
                        let path = index.lock().unwrap_or_else(|p| p.into_inner()).path(&clip)?;
                        Some(Done::Picture(base64::engine::general_purpose::STANDARD.encode(crate::media::cover(&path)?)))
                    };
                    let done = tokio::task::spawn_blocking(work).await.ok().flatten().unwrap_or(Done::Refused(404));
                    s.act(|hub, now| hub.spotify_done(job, done, now)).await;
                    return;
                }
                _ => return,
            };
            let work = move || {
                let path = index.lock().unwrap_or_else(|p| p.into_inner()).path(&clip)?;
                let when = path.metadata().and_then(|m| m.modified()).ok();
                let mut kept = kept.lock().unwrap_or_else(|p| p.into_inner());
                if let Some((_, p)) = kept.get(&path).filter(|(w, _)| *w == when) {
                    return Some(p.bars(part));
                }
                let p = Arc::new(Wave::read(&path).inspect_err(|e| eprintln!("waveform: {}: {e}", path.display())).ok()?);
                kept.insert(path, (when, p.clone()));
                Some(p.bars(part))
            };
            let done = tokio::task::spawn_blocking(work).await.ok().flatten().map_or(Done::Refused(404), Done::Peaks);
            s.act(|hub, now| hub.spotify_done(job, done, now)).await;
        });
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: RP-91.
    #[test]
    fn a_waveform_follows_the_sound() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        // 2 s at 8 kHz, one channel: half as loud, then loud
        let n = 16_000u32;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + n * 2).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend([1u16, 1].iter().flat_map(|x| x.to_le_bytes()));
        wav.extend([8_000u32, 16_000].iter().flat_map(|x| x.to_le_bytes()));
        wav.extend([2u16, 16].iter().flat_map(|x| x.to_le_bytes()));
        wav.extend(b"data");
        wav.extend((n * 2).to_le_bytes());
        for i in 0..n {
            let a: i16 = if i < n / 2 { 10_000 } else { 20_000 };
            wav.extend((if i % 2 == 0 { a } else { -a }).to_le_bytes());
        }
        std::fs::write(&path, wav).unwrap();
        let w = Wave::read(&path).unwrap();
        let p = w.bars(None);
        assert_eq!(p.len(), BARS);
        assert!(p[..290].iter().all(|b| *b == 50) && p[310..].iter().all(|b| *b == 100), "{p:?}");
        // A part: where the sound gets louder is seen to the step; past the end it is silent.
        let p = w.bars(Some((900, 1_100)));
        let up = p.iter().position(|b| *b == 100).unwrap();
        assert!((285..=300).contains(&up) && p[..up].iter().all(|b| *b >= 50), "{p:?}");
        assert!(w.bars(Some((1_900, 2_100)))[310..].iter().all(|b| *b == 0));
        assert!(w.bars(Some((90_000, 91_000))).iter().all(|b| *b == 0));
        std::fs::write(&path, b"no sound").unwrap();
        assert!(Wave::read(&path).is_err());
    }
}
