//! OV DJ Desktop's own sound (#90): the headphones' mix that OV DJ sends over the network, on an output of this computer. The box
//! mixes it, so everything about it (what is heard, the levels, the arena in it) is commands to the box, as when the
//! headphones are the box's own; this only plays what comes.
//!
//! Two threads for as long as someone listens: one has the connection (`/sound` on the server's web port, see
//! `ovcp/src/server.rs`), the other the sound card. Between them is a [`Buffer`]. Each tries again by itself. The other way, the speaker's voice: [`voice`].

pub mod player;
mod secure;
pub mod voice;

use std::ffi::{CStr, CString, c_char};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use player::{Player, PsPlayer};
use secure::Way;

use opusic_c::{Channels, Decoder, SampleRate};
use ovdj_link::buffer::Buffer;
use ovdj_link::{card, kind, message, parse};
use tungstenite::{Message, WebSocket};

/// A packet's samples, both sides.
const FRAME: usize = 960 * 2;
/// How long a connection may take, and how long the server may be silent: it sends 50 packets a second.
const WAIT: Duration = Duration::from_secs(3);

#[derive(Default)]
struct Shared {
    over: AtomicBool,
    buffer: Mutex<Buffer>,
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    on: bool,
    refused: bool,
    /// What is wrong with the connection, and with the output.
    net: String,
    card: String,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl Shared {
    fn over(&self) -> bool {
        self.over.load(Ordering::Relaxed)
    }
    /// Sleeps, unless it is over before.
    fn sleep(&self, d: Duration) {
        let until = Instant::now() + d;
        while !self.over() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// Someone listens, until it is dropped.
pub struct Listen {
    s: Arc<Shared>,
}

/// Its C name.
pub type PsListen = Listen;

impl Listen {
    pub fn start(host: &str, port: u16, token: &str, key: &str, output: &str) -> Listen {
        let s: Arc<Shared> = Arc::default();
        let (net, card, host, token, key, output) = (s.clone(), s.clone(), host.to_string(), token.to_string(), key.to_string(), output.to_string());
        let threads = [
            std::thread::Builder::new().name("listen".into()).spawn(move || {
                while !net.over() {
                    let e = connection(&net, &host, port, &token, &key).err().unwrap_or_default();
                    let mut st = lock(&net.state);
                    st.on = false;
                    st.net = e;
                    let again = Duration::from_secs(if st.refused { 5 } else { 1 });
                    drop(st);
                    net.sleep(again);
                }
            }),
            std::thread::Builder::new().name("card".into()).spawn(move || output_of(&card, &output)),
        ];
        for t in threads {
            if let Err(e) = t {
                lock(&s.state).net = e.to_string();
            }
        }
        Listen { s }
    }

    pub fn status(&self) -> serde_json::Value {
        let (level, waits) = {
            let mut b = lock(&self.s.buffer);
            (b.take_peak(), b.holds())
        };
        let st = lock(&self.s.state);
        let state = if st.refused {
            "refused"
        } else if st.on {
            "on"
        } else {
            "connecting"
        };
        let error = if st.card.is_empty() { &st.net } else { &st.card };
        serde_json::json!({"state": state, "error": error, "level": level, "waits": waits.round()})
    }
}

impl Drop for Listen {
    fn drop(&mut self) {
        self.s.over.store(true, Ordering::Relaxed);
    }
}

/// `OVDJ_SOUND=null` in the environment: no sound card is used, the clock takes its place (the tests).
fn null() -> bool {
    std::env::var("OVDJ_SOUND").is_ok_and(|v| v == "null")
}

fn listed(all: impl FnOnce() -> Vec<(String, String)>) -> serde_json::Value {
    let all = if null() { vec![("null".into(), "No sound (test)".into())] } else { all() };
    all.into_iter().map(|(id, name)| serde_json::json!({"id": id, "name": name})).collect()
}

/// This computer's outputs, `[{"id":"…","name":"…"}]`.
pub fn outputs() -> serde_json::Value {
    listed(card::outputs)
}

/// Its microphones.
pub fn inputs() -> serde_json::Value {
    listed(card::inputs)
}

/// Plays on `output` until it is over; an output that is not there, or goes away, is tried again.
fn output_of(s: &Arc<Shared>, output: &str) {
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
            b.next(ovdj_link::RATE as f64);
        }
        done = due;
    }
    String::new()
}

fn on(s: &Arc<Shared>, output: &str) -> Result<(), String> {
    let b = s.clone();
    let playing = card::play(output, None, move |rate, out| {
        let mut b = lock(&b.buffer);
        out.iter_mut().for_each(|f| *f = b.next(rate));
    })?;
    lock(&s.state).card.clear();
    while !s.over() {
        if let Some(e) = playing.gone(Duration::from_millis(50)) {
            return Err(e);
        }
    }
    lock(&s.buffer).close();
    std::thread::sleep(Duration::from_millis(60)); // to silence first
    Ok(())
}

/// A connection to the server's `/sound`, with the first message sent. With `key`, a box's, it is encrypted, and only with that key.
fn connect(host: &str, port: u16, key: &str, first: &serde_json::Value) -> Result<WebSocket<Way>, String> {
    let text = |e: std::io::Error| e.to_string();
    let mut tcp = Err("the server's name is not known here".to_string());
    for at in (host, port).to_socket_addrs().map_err(text)? {
        tcp = TcpStream::connect_timeout(&at, WAIT).map_err(text);
        if tcp.is_ok() {
            break;
        }
    }
    let tcp = tcp?;
    tcp.set_read_timeout(Some(WAIT)).map_err(text)?;
    tcp.set_write_timeout(Some(WAIT)).map_err(text)?;
    tcp.set_nodelay(true).map_err(text)?;
    let name = if host.contains(':') { format!("[{host}]") } else { host.to_string() };
    let way = if key.is_empty() { Way::Plain(tcp) } else { secure::way(tcp, key)? };
    let scheme = if key.is_empty() { "ws" } else { "wss" };
    let (mut ws, _) = tungstenite::client(format!("{scheme}://{name}:{port}/sound"), way).map_err(|e| e.to_string())?;
    ws.send(Message::text(first.to_string())).map_err(|e| e.to_string())?;
    Ok(ws)
}

/// One connection for the headphones, from beginning to end.
fn connection(s: &Shared, host: &str, port: u16, token: &str, key: &str) -> Result<(), String> {
    let mut ws = connect(host, port, key, &serde_json::json!({ "token": token }))?;
    let mut dec = Decoder::new(Channels::Stereo, SampleRate::Hz48000).map_err(|e| format!("Opus: {e:?}"))?;
    let mut pcm = vec![0f32; FRAME];
    let mut next = None::<u32>;
    while !s.over() {
        match ws.read().map_err(|e| e.to_string())? {
            Message::Text(t) => {
                let v: serde_json::Value = serde_json::from_str(t.as_str()).unwrap_or_default();
                let mut st = lock(&s.state);
                st.refused = v["ok"] != true;
                st.on = !st.refused;
                st.net = v["error"].as_str().unwrap_or_default().to_string();
                if st.refused {
                    return Err(st.net.clone());
                }
            }
            Message::Binary(b) => {
                let Some((kind::LISTEN, n, opus)) = parse(&b) else { continue };
                // one or two left out: Opus fills them in; more is a gap
                let missed = next.map_or(0, |x| n.wrapping_sub(x));
                if missed <= 2 {
                    for _ in 0..missed {
                        if dec.decode_float_to_slice(&[], &mut pcm, false).is_ok() {
                            lock(&s.buffer).push(&pcm);
                        }
                    }
                }
                next = Some(n.wrapping_add(1));
                match dec.decode_float_to_slice(opus, &mut pcm, false) {
                    Ok(k) => lock(&s.buffer).push(&pcm[..(k * 2).min(FRAME)]),
                    Err(e) => return Err(format!("Opus: {e:?}")),
                }
                ws.send(Message::binary(message(kind::HAS, n, &[]))).map_err(|e| e.to_string())?;
            }
            Message::Close(_) => return Err("the server closed the connection".into()),
            _ => {}
        }
    }
    let _ = ws.close(None);
    let _ = ws.flush();
    Ok(())
}

// ---------- for C ----------

fn give(text: String) -> *mut c_char {
    CString::new(text.replace('\0', "")).unwrap_or_default().into_raw()
}

/// # Safety
/// `p` is null or a C string.
unsafe fn take(p: *const c_char) -> String {
    if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into_owned() }
}

#[unsafe(no_mangle)]
pub extern "C" fn ps_outputs() -> *mut c_char {
    give(outputs().to_string())
}

#[unsafe(no_mangle)]
pub extern "C" fn ps_inputs() -> *mut c_char {
    give(inputs().to_string())
}

/// Its C name.
pub type PsVoice = voice::Voice;

/// # Safety
/// Each text is null or a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_voice(
    host: *const c_char,
    port: u16,
    token: *const c_char,
    key: *const c_char,
    name: *const c_char,
    input: *const c_char,
) -> *mut PsVoice {
    let (host, token, key, name, input) = unsafe { (take(host), take(token), take(key), take(name), take(input)) };
    Box::into_raw(Box::new(voice::Voice::start(&host, port, &token, &key, &name, &input)))
}

/// # Safety
/// `v` is null or from [`ps_voice`], and not stopped.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_voice_set(v: *const PsVoice, gain: f32, gate: f32) {
    if let Some(v) = unsafe { v.as_ref() } {
        v.set(gain, gate);
    }
}

/// # Safety
/// `v` is null or from [`ps_voice`], and not stopped.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_voice_hold(v: *const PsVoice, down: bool, duck: f64, channel: u32) {
    if let Some(v) = unsafe { v.as_ref() } {
        v.hold(down, duck, channel);
    }
}

/// # Safety
/// `v` is null or from [`ps_voice`], and not stopped.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_voice_try(v: *const PsVoice, on: bool) {
    if let Some(v) = unsafe { v.as_ref() } {
        v.try_out(on);
    }
}

/// # Safety
/// `v` is null or from [`ps_voice`], and not stopped.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_voice_status(v: *const PsVoice) -> *mut c_char {
    give(unsafe { v.as_ref() }.map_or_else(|| "{}".into(), |v| v.status().to_string()))
}

/// # Safety
/// `v` is null or from [`ps_voice`], and not stopped.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_voice_stop(v: *mut PsVoice) {
    if !v.is_null() {
        drop(unsafe { Box::from_raw(v) });
    }
}

/// # Safety
/// Each text is null or a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_listen(host: *const c_char, port: u16, token: *const c_char, key: *const c_char, output: *const c_char) -> *mut PsListen {
    let (host, token, key, output) = unsafe { (take(host), take(token), take(key), take(output)) };
    Box::into_raw(Box::new(Listen::start(&host, port, &token, &key, &output)))
}

/// # Safety
/// `l` is null or from [`ps_listen`], and not stopped.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_listen_status(l: *const PsListen) -> *mut c_char {
    give(unsafe { l.as_ref() }.map_or_else(|| "{}".into(), |l| l.status().to_string()))
}

/// # Safety
/// `l` is null or from [`ps_listen`], and not stopped.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_listen_stop(l: *mut PsListen) {
    if !l.is_null() {
        drop(unsafe { Box::from_raw(l) });
    }
}

/// # Safety
/// `file` and `output` are C strings.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_play(file: *const c_char, output: *const c_char) -> *mut PsPlayer {
    let (file, output) = unsafe { (take(file), take(output)) };
    Box::into_raw(Box::new(Player::start(&file, &output)))
}

/// # Safety
/// `p` is null or from [`ps_play`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_play_fade(p: *const PsPlayer) {
    if let Some(p) = unsafe { p.as_ref() } {
        p.stop();
    }
}

/// # Safety
/// `p` is null or from [`ps_play`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_play_status(p: *const PsPlayer) -> *mut c_char {
    give(unsafe { p.as_ref() }.map_or_else(|| "{}".into(), |p| p.status().to_string()))
}

/// # Safety
/// `p` is null or from [`ps_play`], and not used after this.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_play_end(p: *mut PsPlayer) {
    if !p.is_null() {
        drop(unsafe { Box::from_raw(p) });
    }
}

/// # Safety
/// `text` is null or from this library, and not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_text_free(text: *mut c_char) {
    if !text.is_null() {
        drop(unsafe { CString::from_raw(text) });
    }
}
