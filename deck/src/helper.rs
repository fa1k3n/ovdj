//! rinkdj-deck's RCP client (SD-11): TCP to the server, `HELLO 0.1 deck-<host>`, `SUBSCRIBE`, a keepalive `PING`
//! every 5 s (the server closes a connection silent for 15 s; a PING not answered within 10 s counts as a lost
//! connection), every command tagged with `REQ`, and a reconnect with backoff. The keys are worked out from the
//! server's state (keys.rs) and handed to the device thread as frames; its key presses come back as events.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpStream;
use tokio::sync::{mpsc, watch};

use crate::config::Watched;
use crate::face::{Event, Frame, KEYS, KeyFace};
use crate::keys::{self, Action, View};
use crate::rcp::{Framer, Msg, State, quote};

/// How long the score keys and New game must be held (SD-06, SD-15).
pub const HOLD: Duration = Duration::from_secs(2);
/// The keepalive: a PING this often, and the connection given up when one is not answered within `PING_LOST`.
pub const PING_EVERY: Duration = Duration::from_secs(5);
pub const PING_LOST: Duration = Duration::from_secs(10);
/// How often the keys are worked out again (the time left moves, a hold comes due).
const TICK: Duration = Duration::from_millis(100);
/// Many events come at once (an END, a LOADBG, a WAITING): the state is read once after them.
const REFRESH_AFTER: Duration = Duration::from_millis(40);
const BACKOFF_FIRST: Duration = Duration::from_millis(500);
const BACKOFF_MAX: Duration = Duration::from_secs(5);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

pub struct Options {
    /// The RCP server, `host:port`.
    pub addr: String,
    /// The HELLO name.
    pub name: String,
    /// The settings file (config.rs).
    pub config: PathBuf,
}

/// Logs to stderr, at `info` unless RUST_LOG says otherwise.
pub fn init_logging() {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
}

/// `deck-<hostname>`.
pub fn default_name() -> String {
    let h = std::fs::read_to_string("/proc/sys/kernel/hostname")
        .or_else(|_| std::fs::read_to_string("/etc/hostname"))
        .map(|s| s.trim().split('.').next().unwrap_or("").to_string())
        .unwrap_or_default();
    if h.is_empty() { "deck".into() } else { format!("deck-{h}") }
}

/// What the helper tells whoever started it (the desktop app reads these lines on rinkdj-deck's stdout).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    Rcp(bool),
    Deck(bool),
}

impl std::fmt::Display for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (what, on) = match self {
            Status::Rcp(on) => ("rcp", on),
            Status::Deck(on) => ("deck", on),
        };
        write!(f, "{what} {}", if *on { "connected" } else { "disconnected" })
    }
}

struct Helper {
    opts_name: String,
    st: State,
    cfg: Watched,
    /// Subscribed, and the state read.
    connected: bool,
    deck: bool,
    held: Option<(usize, Instant)>,
    frames: watch::Sender<Frame>,
    status: mpsc::UnboundedSender<Status>,
    prefix: String,
    next: u64,
    /// The commands sent and not answered yet, by REQ id, for the log.
    pending: HashMap<String, String>,
    subscribe: Option<String>,
    hello: Option<String>,
    info: Option<String>,
    refresh_at: Option<Instant>,
    ping: Option<(String, Instant)>,
    pinged: Instant,
    out: Vec<String>,
}

enum End {
    /// The connection is gone, or must go.
    Lost,
    /// The device side went away: stop.
    Quit,
}

impl Helper {
    fn id(&mut self) -> String {
        self.next += 1;
        format!("{}-{}", self.prefix, self.next)
    }

    /// A command, tagged with a REQ id. Returns the id.
    fn send(&mut self, cmd: &str) -> String {
        let id = self.id();
        tracing::debug!("→ {cmd}");
        self.out.push(format!("REQ {id} {cmd}\r\n"));
        self.pending.insert(id.clone(), cmd.to_string());
        id
    }

    fn set_connected(&mut self, on: bool) {
        if self.connected != on {
            self.connected = on;
            self.held = None;
            let _ = self.status.send(Status::Rcp(on));
        }
    }

    fn view(&self, now: Instant) -> View<'_> {
        View { state: &self.st, connected: self.connected, announce: self.cfg.config.announce, now }
    }

    /// The frame for the device thread, sent when it changed.
    fn draw(&mut self, now: Instant) {
        let mut keys: Vec<KeyFace> = keys::faces(&self.view(now));
        if let Some((k, _)) = self.held {
            // A hold in progress shows lit until it acts or is let go.
            keys[k].lit = true;
            keys[k].sub = "Keep holding".into();
        }
        let f = Frame { keys, skin: self.cfg.config.skin.clone(), brightness: self.cfg.config.brightness };
        self.frames.send_if_modified(|old| {
            if *old == f {
                return false;
            }
            *old = f;
            true
        });
    }

    fn on_device(&mut self, e: Event, now: Instant) {
        match e {
            Event::Connected(on) => {
                if self.deck != on {
                    self.deck = on;
                    let _ = self.status.send(Status::Deck(on));
                }
                self.held = None;
            }
            Event::Key { key, down } => {
                if key >= KEYS {
                    return;
                }
                match keys::action(&self.view(now), key) {
                    Some(Action::Now(cmds)) if down => {
                        for c in cmds {
                            self.send(&c);
                        }
                    }
                    Some(Action::Hold(_)) if down => self.held = Some((key, now)),
                    _ if !down && self.held.is_some_and(|(k, _)| k == key) => {
                        tracing::info!("key {key} let go too soon: hold it for {} s", HOLD.as_secs());
                        self.held = None;
                    }
                    _ => {}
                }
            }
        }
        self.draw(now);
    }

    fn on_msg(&mut self, m: Msg, now: Instant) -> Result<(), End> {
        match m {
            Msg::Event { name, body } => {
                if self.st.event(&name, &body, now) && self.refresh_at.is_none() {
                    self.refresh_at = Some(now + REFRESH_AFTER);
                }
            }
            Msg::Reply { req, code, text, line, .. } => {
                let req = req.unwrap_or_default();
                let cmd = self.pending.remove(&req).unwrap_or_default();
                let json = || line.as_deref().and_then(|l| serde_json::from_str::<Value>(l).ok());
                if self.hello.as_deref() == Some(req.as_str()) {
                    self.hello = None;
                    let access = json().and_then(|j| j.get("access").and_then(Value::as_str).map(String::from));
                    if code >= 300 || access.as_deref() == Some("none") {
                        tracing::warn!(
                            "the RCP server does not let {} in ({code} {text}): run rinkdj-deck on the server's own machine",
                            self.opts_name
                        );
                        return Err(End::Lost);
                    }
                } else if self.subscribe.as_deref() == Some(req.as_str()) {
                    self.subscribe = None;
                    match json() {
                        Some(st) if code < 300 => {
                            self.st.apply(&st, true, now);
                            self.set_connected(true);
                        }
                        _ => {
                            tracing::warn!("SUBSCRIBE refused: {code} {text}");
                            return Err(End::Lost);
                        }
                    }
                } else if self.info.as_deref() == Some(req.as_str()) {
                    self.info = None;
                    if let Some(st) = json() {
                        self.st.apply(&st, false, now);
                    }
                } else if self.ping.as_ref().is_some_and(|p| p.0 == req) {
                    self.ping = None;
                } else if code >= 300 {
                    // The server said no (a song plays during New game, OVR has the score, …): the keys show
                    // the state as it is, so nothing else to do.
                    tracing::warn!("{cmd}: {code} {text}");
                } else {
                    tracing::debug!("{cmd}: {code} {text}");
                }
            }
        }
        Ok(())
    }

    fn on_tick(&mut self, now: Instant) -> Result<(), End> {
        if self.cfg.poll() {
            tracing::debug!("settings changed");
        }
        if let Some((key, since)) = self.held {
            if now.duration_since(since) >= HOLD {
                self.held = None;
                if let Some(Action::Hold(cmds)) = keys::action(&self.view(now), key) {
                    for c in cmds {
                        self.send(&c);
                    }
                }
            }
        }
        if self.connected {
            if self.refresh_at.is_some_and(|t| now >= t) && self.info.is_none() {
                self.refresh_at = None;
                self.info = Some(self.send("INFO"));
            }
            if let Some((_, sent)) = &self.ping {
                if now.duration_since(*sent) >= PING_LOST {
                    tracing::warn!("the RCP server did not answer PING for {} s", PING_LOST.as_secs());
                    return Err(End::Lost);
                }
            } else if now.duration_since(self.pinged) >= PING_EVERY {
                self.pinged = now;
                let id = self.send("PING");
                self.ping = Some((id, now));
            }
        }
        self.draw(now);
        Ok(())
    }

    /// One connection, until it is lost.
    async fn serve(&mut self, sock: TcpStream, events: &mut mpsc::UnboundedReceiver<Event>) -> End {
        let _ = sock.set_nodelay(true);
        let (rd, mut wr) = sock.into_split();
        let mut lines = BufReader::new(rd).lines();
        let mut framer = Framer::default();
        let now = Instant::now();
        self.pending.clear();
        self.info = None;
        self.refresh_at = None;
        self.ping = None;
        self.pinged = now;
        let name = quote(&self.opts_name);
        self.hello = Some(self.send(&format!("HELLO 0.1 {name}")));
        self.subscribe = Some(self.send("SUBSCRIBE"));
        let mut tick = tokio::time::interval(TICK);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            if !self.out.is_empty() {
                let text: String = self.out.drain(..).collect();
                if let Err(e) = wr.write_all(text.as_bytes()).await {
                    tracing::warn!("RCP: cannot send: {e}");
                    return End::Lost;
                }
            }
            let r = tokio::select! {
                l = lines.next_line() => match l {
                    Ok(Some(l)) => match framer.line(&l) {
                        Some(m) => self.on_msg(m, Instant::now()),
                        None => Ok(()),
                    },
                    Ok(None) => { tracing::warn!("the RCP server closed the connection"); Err(End::Lost) }
                    Err(e) => { tracing::warn!("RCP: {e}"); Err(End::Lost) }
                },
                e = events.recv() => match e {
                    Some(e) => { self.on_device(e, Instant::now()); Ok(()) }
                    None => Err(End::Quit),
                },
                _ = tick.tick() => self.on_tick(Instant::now()),
            };
            if let Err(end) = r {
                return end;
            }
        }
    }

    /// Without a connection: the keys show it, the deck is still followed, for `wait`.
    async fn idle(&mut self, wait: Duration, events: &mut mpsc::UnboundedReceiver<Event>) -> Result<(), End> {
        let until = tokio::time::Instant::now() + wait;
        let mut tick = tokio::time::interval(TICK);
        loop {
            tokio::select! {
                _ = tokio::time::sleep_until(until) => return Ok(()),
                e = events.recv() => match e {
                    Some(e) => self.on_device(e, Instant::now()),
                    None => return Err(End::Quit),
                },
                _ = tick.tick() => { let _ = self.on_tick(Instant::now()); }
            }
        }
    }
}

/// Drive the deck over RCP until the device side goes away (`events` closes). `frames` goes to the device thread;
/// `status` tells whether the RCP server and the deck are connected.
pub async fn run(opts: Options, frames: watch::Sender<Frame>, mut events: mpsc::UnboundedReceiver<Event>, status: mpsc::UnboundedSender<Status>) {
    let ms = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let mut h = Helper {
        opts_name: opts.name.clone(),
        st: State::default(),
        cfg: Watched::new(opts.config.clone()),
        connected: false,
        deck: false,
        held: None,
        frames,
        status,
        // REQ ids must not repeat across restarts: the server remembers a reply per name and id for 60 s.
        prefix: format!("d{ms:x}"),
        next: 0,
        pending: HashMap::new(),
        subscribe: None,
        hello: None,
        info: None,
        refresh_at: None,
        ping: None,
        pinged: Instant::now(),
        out: Vec::new(),
    };
    let _ = h.status.send(Status::Rcp(false));
    h.draw(Instant::now());
    let mut backoff = BACKOFF_FIRST;
    loop {
        match tokio::time::timeout(CONNECT_TIMEOUT, TcpStream::connect(&opts.addr)).await {
            Ok(Ok(sock)) => {
                tracing::info!("connected to RCP at {} as {}", opts.addr, opts.name);
                let end = h.serve(sock, &mut events).await;
                h.set_connected(false);
                h.out.clear();
                h.draw(Instant::now());
                if matches!(end, End::Quit) {
                    return;
                }
                backoff = BACKOFF_FIRST;
            }
            Ok(Err(e)) => tracing::debug!("RCP at {}: {e}", opts.addr),
            Err(_) => tracing::debug!("RCP at {}: no answer", opts.addr),
        }
        if h.idle(backoff, &mut events).await.is_err() {
            return;
        }
        backoff = (backoff * 2).min(BACKOFF_MAX);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_lines() {
        assert_eq!(Status::Rcp(true).to_string(), "rcp connected");
        assert_eq!(Status::Deck(false).to_string(), "deck disconnected");
        assert!(default_name().starts_with("deck"));
    }
}
