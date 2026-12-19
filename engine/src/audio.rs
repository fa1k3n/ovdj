//! The audio side: carries out the game's effects on its own thread.
//! Local files and Spotify tracks (through librespot, see spotify.rs) play through rodio, with the same volume,
//! fades and pausing (built with the `audio` feature). Streams are simulated for now.

use std::sync::{Arc, mpsc};

use crate::game::Effect;
use crate::spotify::Spotify;

#[derive(Clone)]
pub struct Audio {
    tx: mpsc::Sender<Effect>,
}

impl Audio {
    /// Start the audio thread. `real` false simulates everything.
    pub fn start(real: bool, spotify: Arc<Spotify>) -> Audio {
        let (tx, rx) = mpsc::channel::<Effect>();
        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || run(rx, real, spotify))
            .expect("audio thread");
        Audio { tx }
    }
    pub fn send(&self, e: Effect) {
        let _ = self.tx.send(e);
    }
}

#[cfg(feature = "audio")]
fn run(rx: mpsc::Receiver<Effect>, real: bool, spotify: Arc<Spotify>) {
    use crate::model::Source;
    use rodio::{Decoder, DeviceSinkBuilder, Player, Source as _};
    use std::time::Duration;

    let sink = if real {
        match DeviceSinkBuilder::open_default_sink() {
            Ok(mut s) => {
                s.log_on_drop(false);
                tracing::info!("audio: playing local files on the default output");
                Some(s)
            }
            Err(e) => {
                tracing::warn!("audio: no output device ({e}); playback is simulated");
                None
            }
        }
    } else {
        tracing::info!("audio: simulated");
        None
    };
    let mut player: Option<Player> = None;
    let mut volume = 1.0f32;
    let mut on_spotify = false;
    for e in rx {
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
                let Some(sink) = sink.as_ref() else {
                    tracing::info!("play (simulated) {title} from {start:.1} s");
                    continue;
                };
                if src != Source::Local {
                    tracing::info!("play (simulated, streams are not connected yet) {title} from {start:.1} s");
                    continue;
                }
                let Some(path) = path else {
                    tracing::warn!("{title}: no file");
                    continue;
                };
                let file = match std::fs::File::open(&path) {
                    Ok(f) => f,
                    Err(e) => {
                        tracing::warn!("{title}: cannot open {path}: {e}");
                        continue;
                    }
                };
                let mut dec = match Decoder::try_from(file) {
                    Ok(d) => d,
                    Err(e) => {
                        tracing::warn!("{title}: cannot decode {path}: {e}");
                        continue;
                    }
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
fn run(rx: mpsc::Receiver<Effect>, _real: bool, spotify: Arc<Spotify>) {
    tracing::info!("audio: built without the audio feature; playback is simulated");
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
