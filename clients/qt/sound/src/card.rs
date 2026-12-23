//! The output of this computer. `PUCKSPIN_SOUND=null` in the environment plays on none, by the clock (the tests).

use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::{Shared, lock};

fn null() -> bool {
    std::env::var("PUCKSPIN_SOUND").is_ok_and(|v| v == "null")
}

fn name(d: &cpal::Device) -> String {
    d.description().map(|x| x.name().to_string()).unwrap_or_else(|_| "An output".into())
}

/// (id, name) of each.
pub fn outputs() -> Vec<(String, String)> {
    if null() {
        return vec![("null".into(), "No sound (test)".into())];
    }
    let Ok(all) = cpal::default_host().output_devices() else { return Vec::new() };
    all.filter_map(|d| Some((d.id().ok()?.id().to_string(), name(&d)))).collect()
}

/// Plays on `output` until it is over; an output that is not there, or goes away, is tried again.
pub fn run(s: &Arc<Shared>, output: &str) {
    while !s.over() {
        let e = if null() { by_the_clock(s) } else { on(s, output).err().unwrap_or_default() };
        lock(&s.state).card = e;
        s.sleep(Duration::from_secs(1));
    }
}

fn by_the_clock(s: &Shared) -> String {
    let t = Instant::now();
    let mut done = 0u64;
    while !s.over() {
        std::thread::sleep(Duration::from_millis(10));
        let due = t.elapsed().as_millis() as u64 * 48;
        let mut b = lock(&s.buffer);
        for _ in done..due {
            b.next(48_000.0);
        }
        done = due;
    }
    String::new()
}

fn on(s: &Arc<Shared>, output: &str) -> Result<(), String> {
    let host = cpal::default_host();
    let d = if output.is_empty() {
        host.default_output_device().ok_or("this computer has no sound output")?
    } else {
        host.output_devices()
            .map_err(|e| e.to_string())?
            .find(|d| d.id().is_ok_and(|x| x.id() == output))
            .ok_or("the output chosen is not there: plugged in and switched on?")?
    };
    let has = d.default_output_config().map_err(|e| e.to_string())?;
    let config = has.config();
    let (ch, rate) = (config.channels as usize, config.sample_rate as f64);
    let (tx, gone) = mpsc::channel();
    let b = s.clone();
    let stream = d
        .build_output_stream(
            config,
            move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let mut b = lock(&b.buffer);
                for f in out.chunks_mut(ch) {
                    let [l, r] = b.next(rate);
                    match f {
                        [one] => *one = (l + r) / 2.0,
                        [a, b, rest @ ..] => {
                            (*a, *b) = (l, r);
                            rest.fill(0.0);
                        }
                        [] => {}
                    }
                }
            },
            move |e: cpal::Error| {
                if !matches!(e.kind(), cpal::ErrorKind::Xrun) {
                    let _ = tx.send(e.to_string());
                }
            },
            None,
        )
        .map_err(|e| e.to_string())?;
    stream.play().map_err(|e| e.to_string())?;
    lock(&s.state).card.clear();
    while !s.over() {
        if let Ok(e) = gone.recv_timeout(Duration::from_millis(50)) {
            return Err(e);
        }
    }
    lock(&s.buffer).close();
    std::thread::sleep(Duration::from_millis(60)); // to silence first
    Ok(())
}
