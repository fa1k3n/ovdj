//! A sound card's output and input, through the sound server (PipeWire or PulseAudio) or the system's own interface. The names
//! are its ids; an empty one is the system's default.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::Duration;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, ErrorKind};

use crate::RATE;

pub type Frame = [f32; 2];

/// A stream that runs until it is dropped.
pub struct Running {
    _stream: cpal::Stream,
    gone: mpsc::Receiver<String>,
    late: Arc<AtomicU32>,
}

impl Running {
    /// Why it has stopped, when it has; waits for that for `d` at most.
    pub fn gone(&self, d: Duration) -> Option<String> {
        self.gone.recv_timeout(d).ok()
    }
    /// How long between here and the card, as the sound server says, µs.
    pub fn late(&self) -> Arc<AtomicU32> {
        self.late.clone()
    }
}

fn name(d: &Device) -> String {
    d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| "Unknown".into())
}

fn list(all: Result<impl Iterator<Item = Device>, cpal::Error>) -> Vec<(String, String)> {
    all.map(|ds| ds.filter_map(|d| Some((d.id().ok()?.id().to_string(), name(&d)))).collect()).unwrap_or_default()
}

/// (id, name) of each.
pub fn outputs() -> Vec<(String, String)> {
    list(cpal::default_host().output_devices())
}

/// (id, name) of each; not what an output plays, which PulseAudio lists as an input too.
pub fn inputs() -> Vec<(String, String)> {
    list(cpal::default_host().input_devices()).into_iter().filter(|(id, _)| !id.ends_with(".monitor")).collect()
}

fn find(all: Result<impl Iterator<Item = Device>, cpal::Error>, id: &str, what: &str) -> Result<Device, String> {
    all.map_err(|e| e.to_string())?
        .find(|d| d.id().is_ok_and(|x| x.id() == id))
        .ok_or_else(|| format!("the {what} chosen is not there: plugged in and switched on?"))
}

/// The buffer: `ms`, or as the system likes it.
fn size(ms: Option<u32>, rate: u32) -> BufferSize {
    ms.map_or(BufferSize::Default, |ms| BufferSize::Fixed(rate * ms / 1000))
}

fn errors() -> (impl FnMut(cpal::Error) + Send + 'static, mpsc::Receiver<String>) {
    let (tx, rx) = mpsc::channel();
    let f = move |e: cpal::Error| {
        if !matches!(e.kind(), ErrorKind::Xrun) {
            let _ = tx.send(e.to_string());
        }
    };
    (f, rx)
}

/// Plays on `output` what `fill` gives for its rate, with a buffer of `ms`.
pub fn play(output: &str, ms: Option<u32>, mut fill: impl FnMut(f64, &mut [Frame]) + Send + 'static) -> Result<Running, String> {
    let host = cpal::default_host();
    let d = if output.is_empty() {
        host.default_output_device().ok_or("this computer has no sound output")?
    } else {
        find(host.output_devices(), output, "output")?
    };
    let mut config = d.default_output_config().map_err(|e| e.to_string())?.config();
    let (ch, rate) = (config.channels as usize, config.sample_rate);
    config.buffer_size = size(ms, rate);
    let (error, gone) = errors();
    let late: Arc<AtomicU32> = Arc::default();
    let l = late.clone();
    let mut frames: Vec<Frame> = Vec::new();
    let stream = d
        .build_output_stream(
            config,
            move |out: &mut [f32], info: &cpal::OutputCallbackInfo| {
                let t = info.timestamp();
                l.store(t.playback.duration_since(t.callback).as_micros() as u32, Ordering::Relaxed);
                frames.clear();
                frames.resize(out.len() / ch, [0.0; 2]);
                fill(rate as f64, &mut frames);
                for (f, x) in out.chunks_mut(ch).zip(&frames) {
                    match f {
                        [one] => *one = (x[0] + x[1]) / 2.0,
                        [a, b, rest @ ..] => {
                            [*a, *b] = *x;
                            rest.fill(0.0);
                        }
                        [] => {}
                    }
                }
            },
            error,
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Running { _stream: stream, gone, late })
}

/// Hands what `input` hears to `got`, both sides made one, at its rate, in pieces of about `ms`.
pub fn record(input: &str, ms: u32, mut got: impl FnMut(f64, &[f32]) + Send + 'static) -> Result<Running, String> {
    let host = cpal::default_host();
    let d = if input.is_empty() {
        host.default_input_device().ok_or("this computer has no microphone")?
    } else {
        find(host.input_devices(), input, "microphone")?
    };
    let has = d.default_input_config().map_err(|e| e.to_string())?;
    let mut config = has.config();
    // Opus' rate when the card has it: nothing to convert then
    if d.supported_input_configs().is_ok_and(|mut c| {
        c.any(|c| {
            c.channels() == config.channels && c.sample_format() == has.sample_format() && (c.min_sample_rate()..=c.max_sample_rate()).contains(&RATE)
        })
    }) {
        config.sample_rate = RATE;
    }
    let (ch, rate) = (config.channels as usize, config.sample_rate);
    config.buffer_size = size(Some(ms), rate);
    let (error, gone) = errors();
    let late: Arc<AtomicU32> = Arc::default();
    let l = late.clone();
    let mut mono: Vec<f32> = Vec::new();
    let stream = d
        .build_input_stream(
            config,
            move |x: &[f32], info: &cpal::InputCallbackInfo| {
                let t = info.timestamp();
                l.store(t.callback.duration_since(t.capture).as_micros() as u32, Ordering::Relaxed);
                mono.clear();
                mono.extend(x.chunks(ch).map(|f| f.iter().sum::<f32>() / ch as f32));
                got(rate as f64, &mono);
            },
            error,
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    Ok(Running { _stream: stream, gone, late })
}
