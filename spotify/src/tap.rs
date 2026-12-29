//! The tap: gets the sound of Spotify's web player into the server's mix (SP-11).
//!
//! The player runs in a browser, whose sound only the server hears,
//! so Spotify goes through the same mix as local files: fades, ducking, volume, stop. Nothing from the browser
//! is heard from the speakers on its own way.
//!
//! Each platform does this its own way behind [`Tap`]:
//! - **Linux** (built): a PipeWire null sink, through its PulseAudio interface. The browser starts with
//!   `PULSE_SINK` set to it, so every stream it opens lands there, and `parec` reads the sink's monitor.
//! - **Windows** (built, #144): the sound of the browser's processes, with WASAPI's process loopback (Windows 10 2004 and later).
//!   It has no private output there, so the browser is turned down to where nobody hears it ([`crate::level`]).
//! - **macOS** (not built yet): a Core Audio process tap (macOS 14.2 and later).

use std::path::Path;
use std::sync::Arc;

use crate::Pcm;

#[cfg(windows)]
mod windows;

/// Samples are interleaved stereo at this rate, as [`crate::RATE`].
pub const RATE: u32 = 44_100;
/// At most this many samples wait in the server (0.1 s of stereo), so the tap adds little delay.
pub const KEEP: usize = 8_820;

pub trait Tap: Send + Sync {
    /// Environment for the browser, so that it plays into the tap.
    fn browser_env(&self) -> Vec<(String, String)>;
    /// The browser's process, for taps that capture by process. Unused on Linux.
    fn watch_pid(&self, _pid: u32) {}
    /// Stop capturing and remove the private output.
    fn close(&self);
}

/// Open the tap for this platform; its samples go into `pcm`. `dir` is Spotify's folder, for what the tap has to remember.
pub fn open(pcm: Arc<Pcm>, dir: &Path) -> Result<Box<dyn Tap>, String> {
    #[cfg(target_os = "linux")]
    {
        let _ = dir;
        linux::PulseTap::open(pcm).map(|t| Box::new(t) as Box<dyn Tap>)
    }
    #[cfg(windows)]
    {
        windows::LoopbackTap::open(pcm, dir).map(|t| Box::new(t) as Box<dyn Tap>)
    }
    #[cfg(not(any(target_os = "linux", windows)))]
    {
        let _ = (pcm, dir);
        Err("Spotify's web player can only be tapped on Linux and Windows so far".into())
    }
}

/// Turns raw little-endian f32 bytes into samples, keeping a part of a frame (stereo) for the next read.
#[derive(Default)]
pub struct Frames {
    rest: Vec<u8>,
}

impl Frames {
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<f32> {
        self.rest.extend_from_slice(bytes);
        let whole = self.rest.len() / 8 * 8;
        let out = self.rest[..whole].as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        self.rest.drain(..whole);
        out
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use std::io::Read;
    use std::process::{Child, Command, Stdio};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use super::{Frames, KEEP, RATE, Tap};
    use crate::Pcm;

    const SINK: &str = "ovdj_spotify";

    pub struct PulseTap {
        module: Option<String>,
        stop: Arc<AtomicBool>,
        child: Arc<Mutex<Option<Child>>>,
    }

    fn pactl(args: &[&str]) -> Result<String, String> {
        let out = Command::new("pactl").args(args).output().map_err(|e| format!("cannot run pactl ({e}); install pulseaudio-utils"))?;
        if !out.status.success() {
            return Err(format!("pactl {}: {}", args.join(" "), String::from_utf8_lossy(&out.stderr).trim()));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Remove sinks left by a server that did not stop cleanly.
    fn unload_stale() {
        if let Ok(list) = pactl(&["list", "short", "modules"]) {
            for line in list.lines().filter(|l| l.contains(&format!("sink_name={SINK}"))) {
                if let Some(id) = line.split_whitespace().next() {
                    let _ = pactl(&["unload-module", id]);
                }
            }
        }
    }

    fn record() -> std::io::Result<Child> {
        Command::new("parec")
            .args([
                &format!("--device={SINK}.monitor"),
                "--raw",
                "--format=float32le",
                &format!("--rate={RATE}"),
                "--channels=2",
                "--latency-msec=10",
            ])
            .args([&format!("--client-name={}", ovdj_names::PRODUCT), "--stream-name=Spotify tap"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
    }

    impl PulseTap {
        pub fn open(pcm: Arc<Pcm>) -> Result<PulseTap, String> {
            unload_stale();
            let module = pactl(&[
                "load-module",
                "module-null-sink",
                &format!("sink_name={SINK}"),
                &format!("rate={RATE}"),
                "channels=2",
                &format!("sink_properties=device.description=\"{} Spotify\"", ovdj_names::PRODUCT),
            ])?
            .trim()
            .to_string();
            let stop = Arc::new(AtomicBool::new(false));
            let child: Arc<Mutex<Option<Child>>> = Arc::new(Mutex::new(None));
            let (s, c) = (stop.clone(), child.clone());
            std::thread::Builder::new()
                .name("spotify-tap".into())
                .spawn(move || {
                    while !s.load(Ordering::SeqCst) {
                        let mut ch = match record() {
                            Ok(ch) => ch,
                            Err(e) => {
                                tracing::warn!("spotify tap: cannot run parec ({e}); install pulseaudio-utils");
                                return;
                            }
                        };
                        let mut out = ch.stdout.take().expect("piped");
                        *c.lock().unwrap() = Some(ch);
                        let mut frames = Frames::default();
                        let mut buf = [0u8; 4096];
                        while let Ok(n) = out.read(&mut buf) {
                            if n == 0 {
                                break;
                            }
                            pcm.push_live(&frames.feed(&buf[..n]), KEEP);
                        }
                        if let Some(mut ch) = c.lock().unwrap().take() {
                            let _ = ch.kill();
                            let _ = ch.wait();
                        }
                        if !s.load(Ordering::SeqCst) {
                            tracing::warn!("spotify tap: parec stopped; starting it again");
                            std::thread::sleep(Duration::from_secs(1));
                        }
                    }
                })
                .map_err(|e| e.to_string())?;
            tracing::info!("spotify tap: the browser plays into the {SINK} sink, which only the server hears");
            Ok(PulseTap { module: Some(module), stop, child })
        }
    }

    impl Tap for PulseTap {
        fn browser_env(&self) -> Vec<(String, String)> {
            vec![("PULSE_SINK".into(), SINK.into())]
        }
        fn close(&self) {
            self.stop.store(true, Ordering::SeqCst);
            if let Some(mut ch) = self.child.lock().unwrap().take() {
                let _ = ch.kill();
                let _ = ch.wait();
            }
            if let Some(m) = &self.module {
                let _ = pactl(&["unload-module", m]);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_keep_a_split_frame_for_the_next_read() {
        let mut f = Frames::default();
        let bytes: Vec<u8> = [0.5f32, -0.5, 0.25, -0.25].iter().flat_map(|x| x.to_le_bytes()).collect();
        assert_eq!(f.feed(&bytes[..11]), vec![0.5, -0.5], "one whole frame; three bytes wait");
        assert_eq!(f.feed(&bytes[11..]), vec![0.25, -0.25]);
        assert!(f.feed(&[]).is_empty());
    }
}
