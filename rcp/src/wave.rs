//! A file's waveform (#94): how loud it is along its length, for a screen to draw. The whole file is decoded, off the
//! server's threads, and what came out is kept until the file changes. Its cover too: the picture in the file.

use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::SystemTime;

use base64::Engine;
use rodio::{Decoder, Source};

use crate::hub::{Done, JobOp};
use crate::media::MediaIndex;
use crate::server::Shared;

/// How many bars a waveform has: more than a screen draws.
pub const BARS: usize = 600;

/// The loudness (RMS) of `BARS` even parts of the file, 0 to 100, the loudest 100.
pub fn peaks(path: &Path) -> Result<Vec<u8>, String> {
    let dec = Decoder::try_from(File::open(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    // By 20 ms: the length is known only at the end.
    let part = (dec.sample_rate().get() as usize * dec.channels().get() as usize / 50).max(1);
    let (mut sums, mut sum, mut n) = (Vec::new(), 0.0f64, 0);
    for s in dec {
        sum += f64::from(s) * f64::from(s);
        n += 1;
        if n == part {
            sums.push(sum);
            (sum, n) = (0.0, 0);
        }
    }
    if n > 0 {
        sums.push(sum);
    }
    if sums.is_empty() {
        return Err("no sound in it".into());
    }
    let bar = |i: usize| {
        let (a, b) = (i * sums.len() / BARS, ((i + 1) * sums.len()).div_ceil(BARS));
        let of = &sums[a..b.max(a + 1).min(sums.len())];
        (of.iter().sum::<f64>() / of.len() as f64).sqrt()
    };
    let bars: Vec<f64> = (0..BARS).map(bar).collect();
    let most = bars.iter().copied().fold(f64::MIN_POSITIVE, f64::max);
    Ok(bars.iter().map(|b| (b / most * 100.0).round() as u8).collect())
}

type Kept = HashMap<PathBuf, (Option<SystemTime>, Vec<u8>)>;

/// Answer the hub's waveform jobs from the media folder's files, one at a time.
pub fn attach(s: &Shared, index: Arc<Mutex<MediaIndex>>) {
    let (shared, kept) = (s.clone(), Arc::new(Mutex::new(Kept::new())));
    s.set_waves(Arc::new(move |job| {
        let (s, index, kept) = (shared.clone(), index.clone(), kept.clone());
        tokio::spawn(async move {
            let clip = match job.op.clone() {
                JobOp::Waveform(clip) => clip,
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
                    return Some(p.clone());
                }
                let p = peaks(&path).inspect_err(|e| eprintln!("waveform: {}: {e}", path.display())).ok()?;
                kept.insert(path, (when, p.clone()));
                Some(p)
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
        let p = peaks(&path).unwrap();
        assert_eq!(p.len(), BARS);
        assert!(p[..290].iter().all(|b| *b == 50) && p[310..].iter().all(|b| *b == 100), "{p:?}");
        std::fs::write(&path, b"no sound").unwrap();
        assert!(peaks(&path).is_err());
    }
}
