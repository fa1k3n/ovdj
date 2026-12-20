//! The audio side: carries out the game's effects on its own thread.
//! Local files and Spotify tracks play through rodio, with the same volume, fades and pausing (built with the
//! `audio` feature). Streams are simulated for now.
//!
//! It also says how the output is (#1): `ok`, `missing` (no device found yet), `lost` (it went away while
//! running) or `off` (simulated on purpose). A missing or lost device is tried again every 2 s. A local file that
//! cannot be opened or decoded is reported the same way as a Spotify track that cannot play, so the game moves on
//! and every screen says so.

use std::sync::{Arc, mpsc};

use serde::Serialize;
use tokio::sync::{mpsc::UnboundedSender, watch};

use crate::game::Effect;
use crate::spotify::{Failure, Spotify};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(not(feature = "audio"), allow(dead_code))]
pub enum Output {
    Ok,
    /// No output device was found; tried again every 2 s.
    Missing,
    /// The device went away while running; tried again every 2 s.
    Lost,
    /// Simulated on purpose (`--no-audio`, or built without the `audio` feature).
    Off,
}

/// How the sound output is, for every screen.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Health {
    pub output: Output,
    /// What went wrong last, in words for the operator: the device, or a file that could not play.
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct Audio {
    tx: mpsc::Sender<Effect>,
}

impl Audio {
    /// Start the audio thread. `real` false simulates everything. Files that cannot play are sent to `fails`.
    pub fn start(real: bool, spotify: Arc<Spotify>, fails: UnboundedSender<Failure>) -> (Audio, watch::Receiver<Health>) {
        let (tx, rx) = mpsc::channel::<Effect>();
        let (health_tx, health) = watch::channel(Health { output: if real { Output::Missing } else { Output::Off }, error: None });
        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || run(rx, real, spotify, fails, health_tx))
            .expect("audio thread");
        (Audio { tx }, health)
    }
    pub fn send(&self, e: Effect) {
        let _ = self.tx.send(e);
    }
}

#[cfg_attr(not(feature = "audio"), allow(dead_code))]
/// Words for a file that cannot play, after the track's title (as in "Rock the Rink could not be played: …").
pub fn file_problem(e: &std::io::Error) -> String {
    match e.kind() {
        std::io::ErrorKind::NotFound => "could not be played: the file is missing".into(),
        std::io::ErrorKind::PermissionDenied => "could not be played: the file cannot be read (permission)".into(),
        _ => format!("could not be played: the file cannot be read ({e})"),
    }
}

#[cfg(feature = "audio")]
fn run(rx: mpsc::Receiver<Effect>, real: bool, spotify: Arc<Spotify>, fails: UnboundedSender<Failure>, health: watch::Sender<Health>) {
    use crate::model::Source;
    use rodio::{CpalErrorKind, Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source as _};
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    const RETRY: Duration = Duration::from_secs(2);
    // Set by the device's error callback when the device is gone; read here.
    let gone: Arc<Mutex<Option<String>>> = Arc::default();
    let open = |gone: &Arc<Mutex<Option<String>>>| -> Result<MixerDeviceSink, String> {
        let g = gone.clone();
        let mut s = DeviceSinkBuilder::from_default_device()
            .map_err(|e| e.to_string())?
            .with_error_callback(move |e: rodio::CpalError| match e.kind() {
                CpalErrorKind::DeviceNotAvailable | CpalErrorKind::HostUnavailable | CpalErrorKind::StreamInvalidated => {
                    *g.lock().unwrap_or_else(|p| p.into_inner()) = Some(e.to_string());
                }
                CpalErrorKind::Xrun => tracing::debug!("audio: {e}"),
                _ => tracing::warn!("audio: {e}"),
            })
            .open_stream()
            .map_err(|e| e.to_string())?;
        s.log_on_drop(false);
        Ok(s)
    };
    let set = |output: Output, error: Option<String>| {
        health.send_if_modified(|h| {
            let new = Health { output, error: error.or_else(|| if output == Output::Ok { None } else { h.error.clone() }) };
            let changed = *h != new;
            *h = new;
            changed
        });
    };
    // A file that cannot play: the game moves on, and the screens are told (#1).
    let fail = |path: &str, text: String| {
        tracing::warn!("{path}: {text}");
        let _ = fails.send(Failure { path: path.to_string(), text: text.clone() });
        health.send_modify(|h| h.error = Some(text));
    };

    let mut sink: Option<MixerDeviceSink> = None;
    let mut tried: Option<Instant> = None;
    if !real {
        tracing::info!("audio: simulated");
    }
    let mut player: Option<Player> = None;
    let mut volume = 1.0f32;
    let mut on_spotify = false;
    loop {
        // The device: notice when it is gone, and try again while there is none.
        if let Some(why) = gone.lock().unwrap_or_else(|p| p.into_inner()).take() {
            if sink.take().is_some() {
                player = None;
                tracing::error!("audio: the output device is gone ({why}); trying again every 2 s");
                set(Output::Lost, Some(format!("The sound output stopped: {why}")));
                tried = None;
            }
        }
        if real && sink.is_none() && tried.is_none_or(|t| t.elapsed() >= RETRY) {
            let was = health.borrow().output;
            tried = Some(Instant::now());
            match open(&gone) {
                Ok(s) => {
                    tracing::info!("audio: playing on the default output");
                    sink = Some(s);
                    // The App restarts what should be playing when this goes back to ok.
                    set(Output::Ok, None);
                }
                // A lost device stays "lost" until it is back.
                Err(e) if was != Output::Lost => {
                    if health.borrow().error.is_none() {
                        tracing::error!("audio: no output device ({e}); trying again every 2 s");
                    }
                    set(Output::Missing, Some(format!("No sound output: {e}")));
                }
                Err(_) => {}
            }
        }
        let e = match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(e) => e,
            Err(mpsc::RecvTimeoutError::Timeout) => continue,
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        };
        match e {
            Effect::Play { src, path, title, start } => {
                if let Some(p) = player.take() {
                    p.stop();
                }
                if std::mem::take(&mut on_spotify) {
                    spotify.stop();
                }
                if src == Source::Spotify {
                    on_spotify = true;
                    let pcm = spotify.play(path.as_deref().unwrap_or(""), start);
                    match (pcm, sink.as_ref()) {
                        (Some(pcm), Some(sink)) => {
                            let p = Player::connect_new(sink.mixer());
                            p.set_volume(volume * volume);
                            p.append(pcm);
                            tracing::info!("play {title} from Spotify at {start:.1} s");
                            player = Some(p);
                        }
                        _ => tracing::info!("play (simulated) {title} from Spotify at {start:.1} s"),
                    }
                    continue;
                }
                if src != Source::Local {
                    tracing::info!("play (simulated, streams are not connected yet) {title} from {start:.1} s");
                    continue;
                }
                if !real {
                    tracing::info!("play (simulated) {title} from {start:.1} s");
                    continue;
                }
                let Some(path) = path else {
                    tracing::warn!("{title}: no file");
                    continue;
                };
                // The file is checked even without a device, so a missing file shows before the match.
                let file = match std::fs::File::open(&path) {
                    Ok(f) => f,
                    Err(e) => {
                        fail(&path, file_problem(&e));
                        continue;
                    }
                };
                let mut dec = match Decoder::try_from(file) {
                    Ok(d) => d,
                    Err(e) => {
                        fail(&path, format!("could not be played: the file cannot be decoded ({e})"));
                        continue;
                    }
                };
                let Some(sink) = sink.as_ref() else {
                    tracing::info!("play (no output) {title} from {start:.1} s");
                    continue;
                };
                if start > 0.0 {
                    if let Err(e) = dec.try_seek(Duration::from_secs_f64(start)) {
                        tracing::warn!("{title}: cannot seek to {start:.1} s: {e}");
                    }
                }
                let p = Player::connect_new(sink.mixer());
                p.set_volume(volume * volume);
                p.append(dec);
                tracing::info!("play {title} from {start:.1} s");
                player = Some(p);
            }
            Effect::Pause => {
                if let Some(p) = &player {
                    p.pause()
                }
                if on_spotify {
                    spotify.pause()
                }
            }
            Effect::Resume => {
                if let Some(p) = &player {
                    p.play()
                }
                if on_spotify {
                    spotify.resume()
                }
            }
            Effect::Stop => {
                if let Some(p) = player.take() {
                    p.stop()
                }
                if std::mem::take(&mut on_spotify) {
                    spotify.stop()
                }
            }
            Effect::Volume(v) => {
                volume = v.clamp(0.0, 1.0);
                if let Some(p) = &player {
                    p.set_volume(volume * volume) // a curve that sounds like a steady fade
                }
            }
        }
    }
}

#[cfg(not(feature = "audio"))]
fn run(rx: mpsc::Receiver<Effect>, _real: bool, spotify: Arc<Spotify>, _fails: UnboundedSender<Failure>, health: watch::Sender<Health>) {
    tracing::info!("audio: built without the audio feature; playback is simulated");
    health.send_replace(Health { output: Output::Off, error: None });
    for e in rx {
        match e {
            Effect::Play { src, path, title, start } => {
                if src == crate::model::Source::Spotify {
                    spotify.play(path.as_deref().unwrap_or(""), start);
                }
                tracing::info!("play (simulated) {title} from {start:.1} s");
            }
            Effect::Stop => spotify.stop(),
            _ => {}
        }
    }
}
