//! The speaker's voice, from a desk to the arena (#158). It is no song: it has no lane, covers nothing, and is not ducked. Each of
//! the channel's outputs plays it through a stream of its own on the same sound card, with a much shorter buffer than the
//! music's: the speaker hears the arena, and more than about 50 ms late is hard to talk over.
//!
//! That stream is opened when the first desk with a microphone comes, and then stays, silent while nobody talks. Opening it makes the
//! sound server work in shorter steps, and the music skips a few ms (measured): once in an evening will do, at every press not.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use ovdj_link::buffer::Buffer;
use ovdj_link::card::Frame;
use rodio::{ChannelCount, Sample, SampleRate, Source};

/// What the sound card asks for at a time, ms; it holds two of them. The music's is 50 in all.
pub const CARD_MS: u32 = 5;

/// The voice on one output.
pub struct Mouth {
    buffer: Mutex<Buffer>,
    /// It is talked into; else it is silent.
    on: AtomicBool,
    mute: Mutex<Arc<AtomicBool>>,
    level: AtomicU32,
    /// How long from here to the loudspeaker, µs.
    late: Mutex<Arc<AtomicU32>>,
}

impl Default for Mouth {
    fn default() -> Self {
        Mouth {
            buffer: Mutex::new(Buffer::talking()),
            on: AtomicBool::new(false),
            mute: Mutex::default(),
            level: AtomicU32::default(),
            late: Mutex::default(),
        }
    }
}

impl Mouth {
    fn muted(&self) -> bool {
        self.mute.lock().unwrap_or_else(|p| p.into_inner()).load(Ordering::Relaxed)
    }
    fn buffer(&self) -> MutexGuard<'_, Buffer> {
        self.buffer.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub fn set_level(&self, x: f32) {
        self.level.store(x.to_bits(), Ordering::Relaxed);
    }
    pub fn set_late(&self, late: Arc<AtomicU32>) {
        *self.late.lock().unwrap_or_else(|p| p.into_inner()) = late;
    }
    /// It is over: to silence, over a few ms.
    pub fn close(&self) {
        self.buffer().close();
    }
    /// The next frames for a card of this rate.
    pub fn fill(&self, rate: f64, out: &mut [Frame]) {
        if !self.on.load(Ordering::Relaxed) {
            return out.fill([0.0; 2]);
        }
        let g = if self.muted() { 0.0 } else { f32::from_bits(self.level.load(Ordering::Relaxed)) };
        let mut b = self.buffer();
        for f in out {
            *f = b.next(rate).map(|x| x * g);
        }
    }
}

/// Where the voice goes now.
#[derive(Default)]
pub struct Mic {
    mouths: Mutex<Vec<Arc<Mouth>>>,
    wanted: AtomicBool,
}

impl Mic {
    fn mouths(&self) -> MutexGuard<'_, Vec<Arc<Mouth>>> {
        self.mouths.lock().unwrap_or_else(|p| p.into_inner())
    }
    /// A desk with a microphone is there: the outputs are to be ready for it.
    pub fn want(&self) {
        self.wanted.store(true, Ordering::Relaxed);
    }
    pub fn wanted(&self) -> bool {
        self.wanted.load(Ordering::Relaxed)
    }
    /// What is said goes to this one too, from now on.
    pub fn open(&self, m: &Arc<Mouth>, mute: Arc<AtomicBool>, level: f32) {
        *m.buffer() = Buffer::talking();
        *m.mute.lock().unwrap_or_else(|p| p.into_inner()) = mute;
        m.set_level(level);
        m.on.store(true, Ordering::Relaxed);
        self.mouths().push(m.clone());
    }
    pub fn close(&self, m: &Arc<Mouth>) {
        m.close();
        self.mouths().retain(|x| !Arc::ptr_eq(x, m));
    }
    /// A piece of the voice, one side.
    pub fn say(&self, pcm: &[f32]) {
        let both: Vec<f32> = pcm.iter().flat_map(|x| [*x, *x]).collect();
        self.mouths().iter().for_each(|m| m.buffer().push(&both));
    }
    /// How long until what is said now is heard, on the latest of the outputs that are heard; None: on none.
    pub fn late(&self) -> Option<Duration> {
        let of = |m: &Arc<Mouth>| {
            let card = m.late.lock().unwrap_or_else(|p| p.into_inner()).load(Ordering::Relaxed);
            Duration::from_micros((m.buffer().holds() * 1000.0) as u64 + card as u64)
        };
        self.mouths().iter().filter(|m| !m.muted()).map(of).max()
    }
}

/// The voice as a source among the music, where the card gives no second stream: as late as the music is.
pub struct Among {
    mouth: Arc<Mouth>,
    right: Option<f32>,
}

impl Among {
    pub fn new(mouth: Arc<Mouth>) -> Among {
        // the music's buffer
        mouth.set_late(Arc::new(AtomicU32::new(50_000)));
        Among { mouth, right: None }
    }
}

impl Iterator for Among {
    type Item = Sample;
    fn next(&mut self) -> Option<Sample> {
        if let Some(r) = self.right.take() {
            return Some(r);
        }
        let mut f = [[0.0; 2]];
        self.mouth.fill(ovdj_link::RATE as f64, &mut f);
        self.right = Some(f[0][1]);
        Some(f[0][0])
    }
}

impl Source for Among {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).expect("2")
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(ovdj_link::RATE).expect("a rate")
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}
