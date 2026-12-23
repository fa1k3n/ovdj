//! How loud each file is (#109): measured once, in the background, and kept in the media index with the file, so that
//! `MIXER ch LOUDNESS` can play every song as loud as the others.

use std::collections::HashSet;
use std::fs::File;
use std::path::Path;
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};

use ebur128::{EbuR128, Mode};
use rodio::{Decoder, Source};

use crate::grid::Grid;
use crate::media::MediaIndex;
use crate::sound::Loudness;
use crate::tempo::Beats;

/// What is measured of a file: its loudness, its tempo, and where its beats are.
pub type Measured = (Loudness, Option<u32>, Option<Arc<Grid>>);

/// The whole file's loudness (EBU R 128, integrated) and its true peak, and its tempo and beats ([`crate::tempo`]). `tagged` is the
/// tempo it is known to have.
pub fn measure(path: &Path, tagged: Option<u32>) -> Result<Measured, String> {
    let dec = Decoder::try_from(File::open(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let (channels, rate) = (u32::from(dec.channels().get()), dec.sample_rate().get());
    let mut meter = EbuR128::new(channels, rate, Mode::I | Mode::TRUE_PEAK).map_err(|e| e.to_string())?;
    let mut beats = Beats::new(channels, rate);
    let size = channels as usize * 4096;
    let mut part = Vec::with_capacity(size);
    for s in dec {
        part.push(s);
        if part.len() == size {
            meter.add_frames_f32(&part).map_err(|e| e.to_string())?;
            beats.add(&part);
            part.clear();
        }
    }
    part.truncate(part.len() / channels as usize * channels as usize);
    meter.add_frames_f32(&part).map_err(|e| e.to_string())?;
    beats.add(&part);
    let lufs = meter.loudness_global().map_err(|e| e.to_string())?;
    let peak = (0..channels).filter_map(|c| meter.true_peak(c).ok()).fold(0.0, f64::max);
    // Silence, or under 0.4 s, has no loudness: minus infinity, which JSON cannot hold.
    Ok((Loudness { lufs: lufs.max(Loudness::NONE), peak: (20.0 * peak.log10()).max(Loudness::NONE) }, beats.tempo(), beats.grid(tagged)))
}

/// Measure the files that are not, one at a time: now, and again each time `changed` says that the folder did.
/// `progress` gets how many are measured, and of how many; `heard` a song's tempo, when it is news, and its beats.
pub fn spawn(
    index: Arc<Mutex<MediaIndex>>,
    changed: Receiver<()>,
    progress: impl Fn(usize, usize) + Send + 'static,
    heard: impl Fn(&str, Option<u32>, Option<Arc<Grid>>) + Send + 'static,
) {
    let work = move || {
        // Files that cannot be measured are left out until they change.
        let mut bad = HashSet::new();
        let lock = || index.lock().unwrap_or_else(|p| p.into_inner());
        loop {
            let mut since = 0;
            loop {
                let (next, done, of) = lock().unmeasured(&bad);
                progress(done, of);
                let Some((clip, path, mtime, tagged)) = next else { break };
                match measure(&path, tagged) {
                    Ok((l, tempo, beats)) => {
                        let news = lock().measured(&clip, mtime, l, tempo, beats.clone());
                        let tempo = tempo.filter(|_| news);
                        if tempo.is_some() || beats.is_some() {
                            heard(&clip, tempo, beats);
                        }
                        since += 1;
                    }
                    Err(e) => {
                        eprintln!("loudness: {}: {e}", path.display());
                        bad.insert((clip, mtime));
                    }
                }
                if since == 20 {
                    lock().keep();
                    since = 0;
                }
            }
            if since > 0 {
                lock().keep();
            }
            if changed.recv().is_err() {
                return;
            }
        }
    };
    if let Err(e) = std::thread::Builder::new().name("loudness".into()).spawn(work) {
        eprintln!("loudness: not measured: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stereo 48 kHz WAV of a 997 Hz sine at `level` of full scale.
    fn sine(path: &Path, level: f64, secs: f64) {
        let n = (48_000.0 * secs) as u32;
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + n * 4).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend([1u16, 2].iter().flat_map(|x| x.to_le_bytes()));
        wav.extend([48_000u32, 192_000].iter().flat_map(|x| x.to_le_bytes()));
        wav.extend([4u16, 16].iter().flat_map(|x| x.to_le_bytes()));
        wav.extend(b"data");
        wav.extend((n * 4).to_le_bytes());
        for i in 0..n {
            let v = ((f64::from(i) * 997.0 * std::f64::consts::TAU / 48_000.0).sin() * level * 32_767.0) as i16;
            wav.extend([v, v].iter().flat_map(|x| x.to_le_bytes()));
        }
        std::fs::write(path, wav).unwrap();
    }

    /// Requirements: RP-105.
    #[test]
    fn a_file_is_measured_as_the_standard_says() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        // EBU Tech 3341, case 1: a stereo sine at -23 dBFS is -23 LUFS.
        sine(&path, 10f64.powf(-23.0 / 20.0), 3.0);
        let (l, _, _) = measure(&path, None).unwrap();
        assert!((l.lufs + 23.0).abs() < 0.1 && (l.peak + 23.0).abs() < 0.1, "{l:?}");
        sine(&path, 0.0, 1.0);
        assert_eq!(measure(&path, None).unwrap(), (Loudness { lufs: Loudness::NONE, peak: Loudness::NONE }, None, None), "silence");
        std::fs::write(&path, b"no sound").unwrap();
        assert!(measure(&path, None).is_err());
    }

    /// Requirements: RP-105.
    #[test]
    fn the_folder_is_measured_once() {
        let (dir, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        sine(&dir.path().join("a.wav"), 0.1, 1.0);
        sine(&dir.path().join("b.wav"), 0.5, 1.0);
        let mut ix = MediaIndex::open(dir.path(), Some(data.path()));
        ix.scan();
        let ix = Arc::new(Mutex::new(ix));
        let (tx, rx) = std::sync::mpsc::channel();
        let (say, said) = std::sync::mpsc::channel();
        spawn(ix.clone(), rx, move |done, of| say.send((done, of)).unwrap(), |_, _, _| panic!("a tone has no tempo"));
        let next = || said.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
        assert_eq!([next(), next(), next()], [(0, 2), (1, 2), (2, 2)]);
        let of = |ix: &Arc<Mutex<MediaIndex>>, c: &str| ix.lock().unwrap().entry(c).unwrap().loudness.unwrap().lufs;
        assert!((of(&ix, "b") - of(&ix, "a") - 14.0).abs() < 0.1, "five times the level is 14 dB");
        // A new file is measured when the folder is said to have changed.
        sine(&dir.path().join("c.wav"), 0.5, 1.0);
        ix.lock().unwrap().scan();
        tx.send(()).unwrap();
        assert_eq!([next(), next()], [(2, 3), (3, 3)]);
        drop(tx);
        // Kept with the index, for the next start.
        let t = std::time::Instant::now();
        loop {
            if MediaIndex::open(dir.path(), Some(data.path())).unmeasured(&HashSet::new()) == (None, 3, 3) {
                break;
            }
            assert!(t.elapsed().as_secs() < 10, "it was not saved");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    /// Requirements: RP-111, RP-135.
    #[test]
    fn a_tempo_that_is_measured_is_told_and_kept() {
        let (dir, data) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        // a click twice a second, for 12 s: 120 a minute
        let path = dir.path().join("clicks.wav");
        sine(&path, 0.5, 12.0);
        let mut wav = std::fs::read(&path).unwrap();
        for (i, frame) in wav[44..].as_chunks_mut::<4>().0.iter_mut().enumerate() {
            if i % 24_000 > 960 {
                frame.fill(0);
            }
        }
        std::fs::write(&path, wav).unwrap();
        let mut ix = MediaIndex::open(dir.path(), Some(data.path()));
        ix.scan();
        let ix = Arc::new(Mutex::new(ix));
        let (_tx, rx) = std::sync::mpsc::channel();
        let (say, said) = std::sync::mpsc::channel();
        spawn(ix.clone(), rx, |_, _| {}, move |clip, tempo, beats| say.send((clip.to_string(), tempo, beats)).unwrap());
        let (clip, tempo, beats) = said.recv_timeout(std::time::Duration::from_secs(20)).unwrap();
        assert_eq!((clip.as_str(), tempo), ("clicks", Some(120)));
        let beats = beats.expect("beats");
        assert!((22..=26).contains(&beats.beats.len()) && beats.beats[2..20].iter().all(|b| (b + 20) % 500 < 40), "{beats:?}");
        assert_eq!(ix.lock().unwrap().clips()["clicks"].beats, Some(beats));
        assert_eq!(ix.lock().unwrap().clips()["clicks"].tempo, Some(120));
    }

    /// By hand: `LOUDNESS_OF=folder cargo test … -- --ignored the_numbers --nocapture`, to hold against ffmpeg's ebur128.
    #[test]
    #[ignore = "needs a folder of songs"]
    fn the_numbers_of_a_folder() {
        for f in std::fs::read_dir(std::env::var("LOUDNESS_OF").unwrap()).unwrap().flatten().take(12) {
            let t = std::time::Instant::now();
            if let Ok((l, bpm, _)) = measure(&f.path(), None) {
                println!("{:.1} {:.1} {bpm:?} {} ms|{}", l.lufs, l.peak, t.elapsed().as_millis(), f.path().display());
            }
        }
    }
}
