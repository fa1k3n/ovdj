//! Puckspin's own sound (#90): the headphones' mix that OV DJ sends over the network, on an output of this computer. The box
//! mixes it, so everything about it (what is heard, the levels, the arena in it) is commands to the box, as when the
//! headphones are the box's own; this only plays what comes.
//!
//! Two threads for as long as someone listens: one has the connection (`/sound` on the server's web port, see
//! `rcp/src/server.rs`), the other the sound card. Between them is a [`buffer::Buffer`]. Each tries again by itself.

pub mod buffer;
mod card;

use std::ffi::{CStr, CString, c_char};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use opusic_c::{Channels, Decoder, SampleRate};
use tungstenite::Message;

use buffer::Buffer;

/// A packet's samples, both sides.
const FRAME: usize = 960 * 2;
/// The kinds of messages, as in the server.
const LISTEN: u8 = 1;
const HAS: u8 = 2;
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
    pub fn start(host: &str, port: u16, token: &str, output: &str) -> Listen {
        let s: Arc<Shared> = Arc::default();
        let (net, card, host, token, output) = (s.clone(), s.clone(), host.to_string(), token.to_string(), output.to_string());
        let threads = [
            std::thread::Builder::new().name("listen".into()).spawn(move || {
                while !net.over() {
                    let e = connection(&net, &host, port, &token).err().unwrap_or_default();
                    let mut st = lock(&net.state);
                    st.on = false;
                    st.net = e;
                    let again = Duration::from_secs(if st.refused { 5 } else { 1 });
                    drop(st);
                    net.sleep(again);
                }
            }),
            std::thread::Builder::new().name("card".into()).spawn(move || card::run(&card, &output)),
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

/// This computer's outputs, `[{"id":"…","name":"…"}]`.
pub fn outputs() -> serde_json::Value {
    card::outputs().into_iter().map(|(id, name)| serde_json::json!({"id": id, "name": name})).collect()
}

/// One connection, from beginning to end.
fn connection(s: &Shared, host: &str, port: u16, token: &str) -> Result<(), String> {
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
    let (mut ws, _) = tungstenite::client(format!("ws://{name}:{port}/sound"), tcp).map_err(|e| e.to_string())?;
    ws.send(Message::text(serde_json::json!({ "token": token }).to_string())).map_err(|e| e.to_string())?;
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
                let [LISTEN, n0, n1, n2, n3, opus @ ..] = &b[..] else { continue };
                let n = u32::from_le_bytes([*n0, *n1, *n2, *n3]);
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
                let mut has = vec![HAS];
                has.extend(n.to_le_bytes());
                ws.send(Message::binary(has)).map_err(|e| e.to_string())?;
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

/// # Safety
/// Each text is null or a C string.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_listen(host: *const c_char, port: u16, token: *const c_char, output: *const c_char) -> *mut PsListen {
    let (host, token, output) = unsafe { (take(host), take(token), take(output)) };
    Box::into_raw(Box::new(Listen::start(&host, port, &token, &output)))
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
/// `text` is null or from this library, and not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ps_text_free(text: *mut c_char) {
    if !text.is_null() {
        drop(unsafe { CString::from_raw(text) });
    }
}
