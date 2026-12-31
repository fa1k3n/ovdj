//! The speaker's voice to the arena (#158), while Announce is held. The microphone is open only then, or while it is tried in
//! Setup, and nothing is sent when it is only tried.
//!
//! One thread has it all: the connection (`/sound` with `"voice":true`), the microphone, the gate and Opus. A piece is 10 ms:
//! what the card gives, sent at once.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use opusic_c::{Application, Bitrate, Channels, Encoder, SampleRate};
use ovdj_link::card::Running;
use ovdj_link::{RATE, card, kind, message, parse};
use tungstenite::{Message, WebSocket};

use crate::secure::Way;
use crate::{connect, lock, null};

/// A piece, samples: 10 ms.
const PIECE: usize = RATE as usize / 100;
/// The gate stays open this many pieces after the last loud one, for the ends of words.
const HOLD: u32 = 30;
/// What waits to be sent, pieces: more has no use, it would be late.
const WAITS: usize = 5;

struct Shared {
    over: AtomicBool,
    /// Announce is held; it is being tried in Setup.
    hold: AtomicBool,
    tries: AtomicBool,
    /// How much the microphone is raised, and what is too quiet to be sent, dB (as f32's bits).
    gain: AtomicU32,
    gate: AtomicU32,
    state: Mutex<State>,
}

struct State {
    /// "connecting", "ready", "talking", "busy" (someone else talks) or "refused".
    is: &'static str,
    by: String,
    error: String,
    /// The peak of the last pieces, dB, and whether the gate is open.
    level: f32,
    open: bool,
    /// From the mouth to the loudspeaker, ms; None: not measured now.
    delay: Option<f32>,
    /// Of it, for the last piece: this computer, the network, and the server with its sound card.
    parts: [f32; 3],
    duck: f64,
    channel: u32,
}

fn get(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Ordering::Relaxed))
}

pub struct Voice {
    s: Arc<Shared>,
}

impl Voice {
    pub fn start(host: &str, port: u16, token: &str, key: &str, name: &str, input: &str) -> Voice {
        let s = Arc::new(Shared {
            over: AtomicBool::new(false),
            hold: AtomicBool::new(false),
            tries: AtomicBool::new(false),
            gain: AtomicU32::new(0f32.to_bits()),
            gate: AtomicU32::new((-45f32).to_bits()),
            state: Mutex::new(State {
                is: "connecting",
                by: String::new(),
                error: String::new(),
                level: -100.0,
                open: false,
                delay: None,
                parts: [0.0; 3],
                duck: 0.2,
                channel: 0,
            }),
        });
        let (t, host, token, key, name, input) =
            (s.clone(), host.to_string(), token.to_string(), key.to_string(), name.to_string(), input.to_string());
        let r = std::thread::Builder::new().name("voice".into()).spawn(move || run(&t, &host, port, (&token, &key), &name, &input));
        if let Err(e) = r {
            lock(&s.state).error = e.to_string();
        }
        Voice { s }
    }

    pub fn set(&self, gain: f32, gate: f32) {
        self.s.gain.store(gain.to_bits(), Ordering::Relaxed);
        self.s.gate.store(gate.to_bits(), Ordering::Relaxed);
    }

    /// Announce is held, or let go: the music to `duck`, the voice to `channel` (0: the first).
    pub fn hold(&self, down: bool, duck: f64, channel: u32) {
        let mut st = lock(&self.s.state);
        (st.duck, st.channel) = (duck, channel);
        drop(st);
        self.s.hold.store(down, Ordering::Relaxed);
    }

    /// The microphone is tried: its level is shown, and nothing sent.
    pub fn try_out(&self, on: bool) {
        self.s.tries.store(on, Ordering::Relaxed);
    }

    pub fn status(&self) -> serde_json::Value {
        let st = lock(&self.s.state);
        serde_json::json!({"state": st.is, "by": st.by, "error": st.error, "level": st.level, "open": st.open, "delay": st.delay.map(|d| d.round()), "parts": st.parts.map(f32::round)})
    }
}

impl Drop for Voice {
    fn drop(&mut self) {
        self.s.over.store(true, Ordering::Relaxed);
    }
}

/// What the gate lets through: a piece at a time, raised, and never past full scale.
struct Gate {
    held: u32,
    g: f32,
}

impl Gate {
    /// Gives the piece's peak, dB, and whether it is let through.
    fn piece(&mut self, x: &mut [f32], gain: f32, gate: f32) -> (f32, bool) {
        let up = 10f32.powf(gain / 20.0);
        x.iter_mut().for_each(|x| *x *= up);
        let peak = 20.0 * x.iter().fold(1e-5f32, |m, x| m.max(x.abs())).log10();
        self.held = if peak > gate { HOLD } else { self.held.saturating_sub(1) };
        let to = if self.held > 0 { 1.0 } else { 0.0 };
        // open within a ms or two, closed over the piece
        let step = if to > self.g { 1.0 / 72.0 } else { 1.0 / x.len() as f32 };
        for x in x.iter_mut() {
            self.g = if self.g < to { (self.g + step).min(to) } else { (self.g - step).max(to) };
            // straight up to 0.8, then rounded off
            let y = x.abs();
            let y = if y > 0.8 { 0.8 + 0.2 * ((y - 0.8) / 0.2).tanh() } else { y };
            *x = y.copysign(*x) * self.g;
        }
        (peak, self.held > 0)
    }
}

/// The microphone's samples at Opus' rate, whatever the card's.
#[derive(Default)]
struct ToRate {
    last: f32,
    at: f64,
}

impl ToRate {
    fn push(&mut self, rate: f64, x: &[f32], out: &mut VecDeque<f32>) {
        if rate == RATE as f64 {
            out.extend(x);
            return;
        }
        for &y in x {
            while self.at < 1.0 {
                out.push_back(self.last + (y - self.last) * self.at as f32);
                self.at += rate / RATE as f64;
            }
            self.at -= 1.0;
            self.last = y;
        }
    }
}

type Heard = (f64, Vec<f32>);

enum Mic {
    Card(Running),
    /// A 440 Hz tone (the tests), until it is dropped.
    Tone(Arc<AtomicBool>),
}

impl Drop for Mic {
    fn drop(&mut self) {
        if let Mic::Tone(over) = self {
            over.store(true, Ordering::Relaxed);
        }
    }
}

fn open(input: &str, tx: mpsc::SyncSender<Heard>) -> Result<Mic, String> {
    if !null() {
        return card::record(input, 10, move |rate, x| drop(tx.try_send((rate, x.to_vec())))).map(Mic::Card);
    }
    let over: Arc<AtomicBool> = Arc::default();
    let end = over.clone();
    std::thread::spawn(move || {
        for n in 0usize.. {
            if end.load(Ordering::Relaxed) {
                break;
            }
            let x = (0..PIECE).map(|i| ((n * PIECE + i) as f32 / RATE as f32 * 440.0 * std::f32::consts::TAU).sin() * 0.25).collect();
            let _ = tx.try_send((RATE as f64, x));
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    Ok(Mic::Tone(over))
}

/// The microphone while it is open.
struct Open {
    mic: Mic,
    rx: mpsc::Receiver<Heard>,
    to: ToRate,
    /// Not yet a whole piece.
    rest: VecDeque<f32>,
    gate: Gate,
}

impl Open {
    fn new(input: &str) -> Result<Open, String> {
        let (tx, rx) = mpsc::sync_channel(WAITS);
        Ok(Open { mic: open(input, tx)?, rx, to: ToRate::default(), rest: VecDeque::new(), gate: Gate { held: 0, g: 0.0 } })
    }
    /// How long from the mouth to here, ms. The piece itself is in what the server says, which holds all of it.
    fn late(&self) -> f32 {
        match &self.mic {
            Mic::Card(r) => r.late().load(Ordering::Relaxed) as f32 / 1000.0,
            Mic::Tone(_) => 0.0,
        }
    }
    /// The next whole pieces, after `wait` at most.
    fn pieces(&mut self, s: &Shared, wait: Duration) -> Result<Vec<Vec<f32>>, String> {
        if let Mic::Card(r) = &self.mic
            && let Some(e) = r.gone(Duration::ZERO)
        {
            return Err(e);
        }
        if let Ok((rate, x)) = self.rx.recv_timeout(wait) {
            self.to.push(rate, &x, &mut self.rest);
            while let Ok((rate, x)) = self.rx.try_recv() {
                self.to.push(rate, &x, &mut self.rest);
            }
        }
        let mut all = Vec::new();
        while self.rest.len() >= PIECE {
            let mut p: Vec<f32> = self.rest.drain(..PIECE).collect();
            let (level, open) = self.gate.piece(&mut p, get(&s.gain), get(&s.gate));
            let mut st = lock(&s.state);
            (st.level, st.open) = (level.max(st.level - 0.4), open);
            all.push(p);
        }
        Ok(all)
    }
}

fn run(s: &Shared, host: &str, port: u16, let_in: (&str, &str), name: &str, input: &str) {
    let mut mic = None;
    while !s.over.load(Ordering::Relaxed) {
        let r = connection(s, host, port, let_in, name, input, &mut mic);
        let mut st = lock(&s.state);
        st.delay = None;
        if st.is != "refused" {
            st.is = "connecting";
        }
        if let Err(e) = r {
            st.error = e;
        }
        drop(st);
        // while it waits to try again, the microphone can be tried
        let until = Instant::now() + Duration::from_secs(1);
        while Instant::now() < until && !s.over.load(Ordering::Relaxed) {
            if tried(s, input, &mut mic).is_err() {
                break;
            }
        }
    }
}

/// The microphone while it is only tried: 20 ms of it.
fn tried(s: &Shared, input: &str, mic: &mut Option<Open>) -> Result<(), String> {
    if !s.tries.load(Ordering::Relaxed) {
        if mic.take().is_some() {
            (lock(&s.state).level, lock(&s.state).open) = (-100.0, false);
        }
        std::thread::sleep(Duration::from_millis(5));
        return Ok(());
    }
    let r = match mic {
        Some(m) => m.pieces(s, Duration::from_millis(20)).map(|_| ()),
        None => Open::new(input).map(|m| *mic = Some(m)),
    };
    let mut st = lock(&s.state);
    st.error = r.clone().err().unwrap_or_default();
    drop(st);
    if r.is_err() {
        *mic = None;
        std::thread::sleep(Duration::from_millis(500));
    }
    r
}

fn send(ws: &mut WebSocket<Way>, m: Message) -> Result<(), String> {
    ws.send(m).map_err(|e| e.to_string())
}

/// A message that has come, or none now.
fn read(ws: &mut WebSocket<Way>) -> Result<Option<Message>, String> {
    match ws.read() {
        Ok(m) => Ok(Some(m)),
        Err(tungstenite::Error::Io(e)) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

fn connection(s: &Shared, host: &str, port: u16, (token, key): (&str, &str), name: &str, input: &str, mic: &mut Option<Open>) -> Result<(), String> {
    let mut ws = connect(host, port, key, &serde_json::json!({"token": token, "name": name, "voice": true}))?;
    let mut enc = Encoder::new(Channels::Mono, SampleRate::Hz48000, Application::LowDelay).map_err(|e| format!("Opus: {e:?}"))?;
    enc.set_bitrate(Bitrate::Value(64_000)).map_err(|e| format!("Opus: {e:?}"))?;
    let codec = enc.get_look_ahead().unwrap_or(0) as f32 * 1000.0 / RATE as f32;
    let ms = |d: u64| Some(Duration::from_millis(d));
    ws.get_ref().tcp().set_read_timeout(ms(1)).map_err(|e| e.to_string())?;
    let mut opus = vec![0u8; 1500];
    // when each of the last packets went
    let mut sent = [None::<Instant>; 256];
    let (mut n, mut alive) = (0u32, Instant::now());
    // it asked to talk, and may
    let (mut asked, mut may) = (false, false);
    // what was said before the answer came
    let mut first: VecDeque<Vec<f32>> = VecDeque::new();
    while !s.over.load(Ordering::Relaxed) {
        let hold = s.hold.load(Ordering::Relaxed);
        if hold && !asked {
            asked = true;
            let ask = {
                let st = lock(&s.state);
                let mut v = serde_json::json!({"talk": true, "duck": st.duck});
                if st.channel > 0 {
                    v["channel"] = st.channel.into();
                }
                v
            };
            if mic.is_none() {
                match Open::new(input) {
                    Ok(m) => *mic = Some(m),
                    Err(e) => {
                        let mut st = lock(&s.state);
                        (st.error, st.is) = (e, "failed");
                        continue;
                    }
                }
            }
            // each packet builds on the one before: both ends start afresh with each press
            enc.reset().map_err(|e| format!("Opus: {e:?}"))?;
            send(&mut ws, Message::text(ask.to_string()))?;
        } else if !hold && asked {
            asked = false;
            if std::mem::take(&mut may) {
                send(&mut ws, Message::text(r#"{"talk":false}"#))?;
            }
            first.clear();
            let mut st = lock(&s.state);
            (st.is, st.delay) = ("ready", None);
            st.by.clear();
            st.error.clear();
        }
        let talks = hold && asked && !matches!(lock(&s.state).is, "busy" | "failed");
        if talks && let Some(m) = mic {
            let late = m.late() + codec;
            let all = match m.pieces(s, Duration::from_millis(2)) {
                Ok(all) => all,
                Err(e) => {
                    let mut st = lock(&s.state);
                    (st.error, st.is) = (e, "failed");
                    drop(st);
                    *mic = None;
                    if std::mem::take(&mut may) {
                        send(&mut ws, Message::text(r#"{"talk":false}"#))?;
                    }
                    continue;
                }
            };
            first.extend(all);
            while first.len() > WAITS {
                first.pop_front();
            }
            if may {
                for p in first.drain(..) {
                    let len = enc.encode_float_to_slice(&p, &mut opus).map_err(|e| format!("Opus: {e:?}"))?;
                    sent[n as usize % 256] = Some(Instant::now());
                    send(&mut ws, Message::binary(message(kind::VOICE, n, &opus[..len])))?;
                    n = n.wrapping_add(1);
                }
                alive = Instant::now();
            }
            while let Some(m) = read(&mut ws)? {
                match m {
                    Message::Binary(b) => {
                        if let Some((kind::HEARD, k, [a, b, c, d])) = parse(&b) {
                            let there = u32::from_le_bytes([*a, *b, *c, *d]);
                            let mut st = lock(&s.state);
                            if there == u32::MAX {
                                st.error = "The arena has no sound output".into();
                            } else if let Some(t) = sent[k as usize % 256] {
                                st.parts = [late, t.elapsed().as_secs_f32() * 500.0, there as f32 / 1000.0];
                                let all = st.parts.iter().sum::<f32>();
                                st.delay = Some(st.delay.map_or(all, |d| d + (all - d) / 20.0));
                                st.error.clear();
                            }
                        }
                    }
                    m => {
                        let was = may;
                        said(s, &m, &mut may)?;
                        // the server had heard nothing for a moment: it is asked again
                        asked = !(was && !may && lock(&s.state).is == "ready");
                    }
                }
            }
        } else {
            tried(s, input, mic).ok();
            while let Some(m) = read(&mut ws)? {
                said(s, &m, &mut may)?;
            }
            if alive.elapsed() > Duration::from_secs(1) {
                alive = Instant::now();
                send(&mut ws, Message::Ping(Vec::new().into()))?;
            }
        }
    }
    let _ = ws.close(None);
    let _ = ws.flush();
    Ok(())
}

/// What the server says in words.
fn said(s: &Shared, m: &Message, may: &mut bool) -> Result<(), String> {
    match m {
        Message::Text(t) => {
            let v: serde_json::Value = serde_json::from_str(t.as_str()).unwrap_or_default();
            let mut st = lock(&s.state);
            if v["ok"] == true {
                st.is = "ready";
                st.error.clear();
            } else if let Some(e) = v["error"].as_str() {
                st.is = "refused";
                return Err(e.into());
            } else if v["talk"] == true {
                *may = true;
                st.is = "talking";
            } else if v["talk"] == false {
                let lost = std::mem::take(may) && v["by"].is_null();
                (st.is, st.delay) = (if lost { "ready" } else { "busy" }, None);
                st.by = v["by"].as_str().unwrap_or_default().into();
            }
        }
        Message::Close(_) => return Err("the server closed the connection".into()),
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(level: f32) -> Vec<f32> {
        (0..PIECE).map(|i| (i as f32 / 48.0 * std::f32::consts::TAU).sin() * level).collect()
    }

    /// Requirements: DC-95.
    #[test]
    fn the_gate_lets_a_voice_through_and_the_hall_not() {
        let mut g = Gate { held: 0, g: 0.0 };
        // -60 dB: the hall
        let mut x = tone(0.001);
        let (level, open) = g.piece(&mut x, 0.0, -45.0);
        assert!((-61.0..-59.0).contains(&level) && !open && x.iter().all(|x| *x == 0.0), "{level}");
        // -20 dB: open within 2 ms, and nothing of it changed
        let mut x = tone(0.1);
        assert!(g.piece(&mut x, 0.0, -45.0).1);
        assert_eq!(x[100..], tone(0.1)[100..]);
        // the end of a word is let through, then it closes without a step
        let mut left = 0;
        while g.piece(&mut tone(0.001), 0.0, -45.0).1 {
            left += 1;
        }
        assert_eq!(left, HOLD - 1);
        // too loud a voice is rounded off, never past full scale
        let mut x = tone(1.0);
        g.piece(&mut x, 24.0, -45.0);
        assert!(x.iter().all(|x| x.abs() <= 1.0));
    }

    /// Requirements: DC-95. The server ends the talking when it hears nothing for a moment (bad Wi-Fi): still held, it asks again.
    #[test]
    fn held_it_asks_again_when_the_server_lost_it() {
        // SAFETY: no other test here reads the environment
        unsafe { std::env::set_var("OVDJ_SOUND", "null") };
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let v = Voice::start("127.0.0.1", l.local_addr().unwrap().port(), "t", "", "desk", "");
        let mut ws = tungstenite::accept(l.accept().unwrap().0).unwrap();
        ws.get_ref().set_read_timeout(Some(Duration::from_secs(5))).unwrap();
        assert!(ws.read().unwrap().to_string().contains(r#""voice":true"#));
        ws.send(Message::text(r#"{"ok":true}"#)).unwrap();
        v.hold(true, 0.3, 2);
        // each time: it asks, and then its packets come one after another
        let talks = |ws: &mut WebSocket<std::net::TcpStream>| {
            loop {
                if let Message::Text(t) = ws.read().unwrap() {
                    let t: serde_json::Value = serde_json::from_str(t.as_str()).unwrap();
                    assert_eq!(t, serde_json::json!({"talk": true, "duck": 0.3, "channel": 2}));
                    break;
                }
            }
            ws.send(Message::text(r#"{"talk":true}"#)).unwrap();
            let mut last = None;
            for _ in 0..5 {
                let m = ws.read().unwrap().into_data();
                let (k, n, opus) = parse(&m).unwrap();
                assert!(k == kind::VOICE && !opus.is_empty() && last.is_none_or(|l| n == l + 1));
                last = Some(n);
            }
        };
        talks(&mut ws);
        assert_eq!(v.status()["state"], "talking");
        ws.send(Message::text(r#"{"talk":false}"#)).unwrap();
        talks(&mut ws);
        // someone else has it: it waits for the next press
        ws.send(Message::text(r#"{"talk":false,"by":"tablet"}"#)).unwrap();
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!((v.status()["state"].as_str(), v.status()["by"].as_str()), (Some("busy"), Some("tablet")));
    }

    /// Requirements: DC-95.
    #[test]
    fn a_microphone_of_another_rate_keeps_its_pitch() {
        for rate in [44_100.0, 16_000.0, 96_000.0] {
            let (mut r, mut out) = (ToRate::default(), VecDeque::new());
            let x: Vec<f32> = (0..rate as usize).map(|i| (i as f64 / rate * 300.0 * std::f64::consts::TAU).sin() as f32).collect();
            x.chunks(441).for_each(|c| r.push(rate, c, &mut out));
            assert!((47_990..=48_010).contains(&out.len()), "{rate}: {}", out.len());
            let ups = out.iter().zip(out.iter().skip(1)).filter(|(a, b)| **a < 0.0 && **b >= 0.0).count();
            assert!((298..=301).contains(&ups), "{rate}: {ups}");
        }
    }
}
