//! The headphones on a desk elsewhere (#90): what they play, mixed here as for a sound card, goes as Opus to the desks that
//! listen. One mix for all of them, as there is one headphones' lane. No network of its own: [`crate::server`]'s `/sound`
//! joins a desk, and takes its packets.
//!
//! Nothing here ever waits for a desk. A packet that a desk cannot take at once is lost to it, never queued: sound that is
//! late is of no use, and the next packet is 20 ms away.

use std::num::NonZero;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use opusic_c::{Application, Bitrate, Channels, Encoder, SampleRate};
use rodio::Source;

use crate::speakers::{Play, Stream};

/// Opus' own rate.
pub const RATE: u32 = 48_000;
/// A packet's length, ms.
pub const FRAME_MS: u64 = 20;
/// A packet's samples, both sides.
const FRAME: usize = (RATE as u64 * FRAME_MS / 1000) as usize * 2;
/// 128 kbit/s: no difference to the file in the headphones, and nothing to a network.
const BITRATE: u32 = 128_000;

/// A packet: its number, from 0 and one more each, and its Opus.
pub type Packet = Arc<(u32, Vec<u8>)>;
type Send_ = Box<dyn Fn(&Packet) + Send>;

/// The desks that listen.
#[derive(Default)]
pub struct Desks {
    list: Mutex<(u64, Vec<(u64, Send_)>)>,
}

impl Desks {
    /// A desk listens until what this gives is dropped. `send` may not wait.
    pub fn join(self: &Arc<Self>, send: impl Fn(&Packet) + Send + 'static) -> Listening {
        let mut l = self.list.lock().unwrap_or_else(|p| p.into_inner());
        l.0 += 1;
        let id = l.0;
        l.1.push((id, Box::new(send)));
        Listening { desks: self.clone(), id }
    }
    pub fn any(&self) -> bool {
        !self.list.lock().unwrap_or_else(|p| p.into_inner()).1.is_empty()
    }
    fn send(&self, p: &Packet) {
        self.list.lock().unwrap_or_else(|p| p.into_inner()).1.iter().for_each(|(_, f)| f(p));
    }
}

pub struct Listening {
    desks: Arc<Desks>,
    id: u64,
}

impl Drop for Listening {
    fn drop(&mut self) {
        self.desks.list.lock().unwrap_or_else(|p| p.into_inner()).1.retain(|(i, _)| *i != self.id);
    }
}

/// The desks as an output: a mixer with a clock of its own, a packet every 20 ms.
pub struct DeskStream {
    mixer: rodio::mixer::Mixer,
    over: Arc<AtomicBool>,
}

impl DeskStream {
    pub fn open(desks: Arc<Desks>) -> Result<DeskStream, String> {
        let (mixer, mut mix) = rodio::mixer::mixer(NonZero::new(2).expect("2"), NonZero::new(RATE).expect("a rate"));
        let mut enc = Encoder::new(Channels::Stereo, SampleRate::Hz48000, Application::Audio).map_err(|e| format!("Opus: {e:?}"))?;
        enc.set_bitrate(Bitrate::Value(BITRATE)).map_err(|e| format!("Opus: {e:?}"))?;
        let over = Arc::new(AtomicBool::new(false));
        let end = over.clone();
        std::thread::Builder::new()
            .name("desks".into())
            .spawn(move || {
                let mut pcm = vec![0f32; FRAME];
                let mut opus = vec![0u8; 4000];
                let (mut n, mut due) = (0u32, Instant::now());
                while !end.load(Ordering::Relaxed) {
                    pcm.iter_mut().for_each(|x| *x = mix.next().unwrap_or(0.0).clamp(-1.0, 1.0));
                    match enc.encode_float_to_slice(&pcm, &mut opus) {
                        Ok(len) => desks.send(&Arc::new((n, opus[..len].to_vec()))),
                        Err(e) => eprintln!("sound: Opus: {e:?}"),
                    }
                    n = n.wrapping_add(1);
                    due += Duration::from_millis(FRAME_MS);
                    let now = Instant::now();
                    if due > now {
                        std::thread::sleep(due - now);
                    } else if now - due > Duration::from_millis(200) {
                        // the computer was away: go on from here, not all of it at once
                        due = now;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(DeskStream { mixer, over })
    }
}

impl Drop for DeskStream {
    fn drop(&mut self) {
        self.over.store(true, Ordering::Relaxed);
    }
}

impl Stream for DeskStream {
    fn add(&self, src: Box<dyn Source + Send>) -> Box<dyn Play> {
        let p = rodio::Player::connect_new(&self.mixer);
        p.pause();
        p.append(src);
        Box::new(p)
    }
    fn gone(&self) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speakers::Tone;

    /// Requirements: RP-128. What a desk gets is what is played, in step with the clock; a desk that has left gets nothing.
    #[test]
    fn a_desk_gets_the_sound_as_packets() {
        let desks: Arc<Desks> = Arc::default();
        let got: Arc<Mutex<Vec<Packet>>> = Arc::default();
        let g = got.clone();
        let here = desks.join(move |p| g.lock().unwrap().push(p.clone()));
        assert!(desks.any());
        let s = DeskStream::open(desks.clone()).unwrap();
        let p = s.add(Box::new(Tone::new()));
        p.play();
        std::thread::sleep(Duration::from_millis(600));
        drop(here);
        assert!(!desks.any());
        let n = got.lock().unwrap().len();
        assert!((25..=33).contains(&n), "{n} packets in 600 ms");
        std::thread::sleep(Duration::from_millis(60));
        let got = got.lock().unwrap();
        assert_eq!(got.len(), n);
        let mut dec = opusic_c::Decoder::new(Channels::Stereo, SampleRate::Hz48000).unwrap();
        let mut pcm = Vec::new();
        for (i, p) in got.iter().enumerate() {
            assert_eq!(p.0, i as u32);
            let mut out = vec![0f32; FRAME];
            assert_eq!(dec.decode_float_to_slice(&p.1, &mut out, false).unwrap(), FRAME / 2);
            pcm.extend(out);
        }
        // the tone: 440 Hz at -12 dBFS
        let left: Vec<f32> = pcm[19_200..38_400].iter().step_by(2).copied().collect();
        let peak = left.iter().fold(0f32, |m, x| m.max(x.abs()));
        assert!((0.22..0.28).contains(&peak), "peak {peak}");
        let ups = left.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        assert!((86..=90).contains(&ups), "{ups} periods in 200 ms");
    }
}
