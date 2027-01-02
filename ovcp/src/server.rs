//! The network edges (feature `server`): OVCP over TCP (5270, a line per line) and over WebSocket (5271, path
//! `/ovcp`, a text message holds one or more complete lines). Both share one hub, so a screen on one sees the
//! events of a screen on the other. With a web folder, the WebSocket port also serves its files (`/` is its
//! `index.html`), so a browser screen loads from the server it talks to.
//!
//! A connection from the server's own machine (loopback) is trusted; any other must pair first (see
//! [`crate::pair`]). A browser's WebSocket is taken only from this server's own pages, pages on the server's
//! machine, or the origins listed in `ovcp.origins`, so another web page open on a tablet cannot drive it.
//!
//! A connection that sends nothing for [`IDLE`] (15 s) is closed, so a half-open socket (a phone gone off the
//! Wi-Fi) does not linger; screens send `PING` every few seconds. So is one on the web port that does not finish its request, sends no other
//! after it, or takes nothing of its answer (#864). Accepted sockets also have TCP keepalive on.
//! On a box ([`crate::secure`]) there are two more ports, encrypted, and plain text is taken only from the box itself and on its own Wi-Fi.
//! No connection takes more than its share (#358 to #360): there is a most to how many there are, how long a line is, and how much waits
//! for one that does not read ([`crate::handle`]). One that goes over is closed; the others and the music go on.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use axum::Router;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
#[cfg(unix)]
use axum::routing::post;
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::service::TowerToHyperService;
use tokio::io::{AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader, ReadBuf};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::server::TlsStream;

use crate::door::Id;
use crate::handle::{Rx, Shared, Waiting};
use crate::line::Role;
use crate::secure::{Identity, Own, at_encrypted, hostname, only_encrypted};
use crate::seldom::Seldom;
use crate::vitals::{Delay, Line};

/// How long a connection may stay silent (not a line, not a frame) before it is closed.
pub const IDLE: Duration = Duration::from_secs(15);

/// The most connections at once, on all ports together, MCP's too: as many from the server's own machine, and as many from all others. Below the
/// 1024 open files a system gives a service, so that there are always some left for the songs.
const CONNECTIONS: usize = 256;
/// The most from one other computer. A browser has six and the WebSocket.
const FROM_ONE: usize = 64;
/// So many lines of the log are for devices on other computers that come and go, before they are only counted (#802): enough for all of a
/// venue's to come back after a restart.
const VISITS: u32 = 60;
/// The longest line. A big venue's list of songs is a few MB.
const LINE: usize = 16 << 20;
/// The longest WebSocket message from another computer: it is kept until it is whole, before it is known who sends it.
const MESSAGE: usize = 4 << 20;
/// The longest from one that is not let in yet.
const LINE_BEFORE: usize = 64 << 10;
/// How many are connected now, from where.
#[derive(Default)]
struct Guests {
    here: std::sync::Mutex<HashMap<IpAddr, usize>>,
    /// How long it is to each connection and back (#737).
    delays: std::sync::Mutex<HashMap<SocketAddr, Arc<Delay>>>,
}

/// One connection's place; it is free again when this is dropped.
struct Place(Arc<Guests>, SocketAddr, Arc<Delay>);

impl Guests {
    fn enter(self: &Arc<Self>, peer: SocketAddr, trusted: fn(IpAddr) -> bool) -> Option<Place> {
        let ip = peer.ip();
        let mut here = self.here.lock().unwrap_or_else(|p| p.into_inner());
        let own = trusted(ip);
        let like: usize = here.iter().filter(|(i, _)| trusted(**i) == own).map(|(_, n)| n).sum();
        let n = here.entry(ip).or_default();
        if like >= CONNECTIONS || (!own && *n >= FROM_ONE) {
            if *n == 0 {
                here.remove(&ip);
            }
            return None;
        }
        *n += 1;
        let delay = Arc::<Delay>::default();
        self.delays.lock().unwrap_or_else(|p| p.into_inner()).insert(peer, delay.clone());
        Some(Place(self.clone(), peer, delay))
    }

    fn delay(&self, peer: &SocketAddr) -> Option<f32> {
        self.delays.lock().unwrap_or_else(|p| p.into_inner()).get(peer)?.ms()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.0.delays.lock().unwrap_or_else(|p| p.into_inner()).remove(&self.1);
        let (mut here, ip) = (self.0.here.lock().unwrap_or_else(|p| p.into_inner()), self.1.ip());
        if let Some(n) = here.get_mut(&ip) {
            *n -= 1;
            if *n == 0 {
                here.remove(&ip);
            }
        }
    }
}

/// Where a connection comes from, and how.
#[derive(Clone, Copy, Debug)]
pub struct Peer {
    addr: SocketAddr,
    way: Way,
    /// The address of this computer that it came to.
    here: Option<IpAddr>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// In plain text, where that is allowed.
    Plain,
    /// Encrypted.
    Secure,
    /// In plain text where it is not: it is told so, and nothing else.
    Shut,
}

impl Peer {
    #[cfg(feature = "mcp")]
    pub(crate) fn ip(&self) -> IpAddr {
        self.addr.ip()
    }
}

impl std::fmt::Display for Peer {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        self.addr.fmt(f)
    }
}

/// A port's door: it lets in as many as there is room for, and never gives up.
struct Door {
    port: TcpListener,
    guests: Arc<Guests>,
    trusted: fn(IpAddr) -> bool,
    /// Plain text is taken from this computer, and on this network alone. None: from everywhere.
    only: Option<Option<Own>>,
    /// When the log last told of one turned away, or of an error: at most one line in 10 s.
    said: Option<Instant>,
    /// How long one that takes nothing of what is sent to it is kept.
    idle: Duration,
}

impl Door {
    fn say(&mut self, what: std::fmt::Arguments) {
        if self.said.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
            self.said = Some(Instant::now());
            eprintln!("{what}");
        }
    }
}

impl axum::serve::Listener for Door {
    type Io = Guest;
    type Addr = Peer;

    async fn accept(&mut self) -> (Guest, Peer) {
        loop {
            match self.port.accept().await {
                Ok((sock, peer)) => match self.guests.enter(peer, self.trusted) {
                    Some(place) => {
                        keepalive(&sock);
                        let here = sock.local_addr().ok().map(|l| l.ip().to_canonical());
                        let own = |net: Own| here.is_some_and(|l| net.has(l, peer.ip()));
                        let open = (self.trusted)(peer.ip()) || self.only.is_none_or(|net| net.is_some_and(own));
                        let way = if open { Way::Plain } else { Way::Shut };
                        return (Guest { sock: Sock::Plain(sock), place, idle: self.idle, full: None }, Peer { addr: peer, way, here });
                    }
                    None => self.say(format_args!("{peer}: too many connections; closed")),
                },
                // One that was gone before it came in is no one else's trouble. Without files to open, some close in a while.
                Err(e) => {
                    self.say(format_args!("a connection could not be taken: {e}"));
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        }
    }

    fn local_addr(&self) -> std::io::Result<Peer> {
        Ok(Peer { addr: self.port.local_addr()?, way: Way::Plain, here: None })
    }
}

/// Whoever has agreed on the encryption, and from where.
type Agreed = (Guest, Peer);

/// A door behind which everything is encrypted. Each agrees on that beside the others, so one that is slow holds nobody up.
struct SecureDoor {
    door: Door,
    identity: Identity,
    /// The web's: a browser that comes without encryption is let in as [`Way::Shut`], to be told where to go.
    web: bool,
    ready: (tokio::sync::mpsc::Sender<Agreed>, tokio::sync::mpsc::Receiver<Agreed>),
}

impl SecureDoor {
    fn new(door: Door, identity: Identity, web: bool) -> SecureDoor {
        SecureDoor { door, identity, web, ready: tokio::sync::mpsc::channel(16) }
    }
}

impl axum::serve::Listener for SecureDoor {
    type Io = Guest;
    type Addr = Peer;

    async fn accept(&mut self) -> (Guest, Peer) {
        loop {
            let (guest, peer) = tokio::select! {
                Some(done) = self.ready.1.recv() => return done,
                new = self.door.accept() => new,
            };
            let (tls, web, ready) = (self.identity.acceptor.clone(), self.web, self.ready.0.clone());
            tokio::spawn(async move {
                let agreed = tokio::time::timeout(crate::secure::HANDSHAKE, async {
                    let Guest { sock: Sock::Plain(sock), place, idle, full } = guest else { return None };
                    let mut first = [0];
                    // 22: how TLS begins
                    if web && sock.peek(&mut first).await.ok()? == 1 && first[0] != 22 {
                        return Some((Guest { sock: Sock::Plain(sock), place, idle, full }, Peer { way: Way::Shut, ..peer }));
                    }
                    let sock = Sock::Secure(Box::new(tls.accept(sock).await.ok()?));
                    Some((Guest { sock, place, idle, full }, Peer { way: Way::Secure, ..peer }))
                });
                if let Ok(Some(done)) = agreed.await {
                    let _ = ready.send(done).await;
                }
            });
        }
    }

    fn local_addr(&self) -> std::io::Result<Peer> {
        axum::serve::Listener::local_addr(&self.door)
    }
}

/// A connection and its place.
struct Guest {
    sock: Sock,
    place: Place,
    idle: Duration,
    full: Option<Full>,
}

/// There is no room for more of what is sent to it.
struct Full {
    /// Until when it may take nothing.
    until: Pin<Box<tokio::time::Sleep>>,
    /// How much was on its way, and had not come there, when that began.
    left: Option<u64>,
    /// So many times more it may, where the system does not say how much is left.
    more: u8,
}

impl Guest {
    /// What came of sending: an error once nothing has been taken for [`Guest::idle`], or else it would keep its place for ever (#864).
    /// There is room again only when much of what waits has gone, which can take longer than that on a weak Wi-Fi. So one that has
    /// taken something meanwhile goes on.
    fn taken<T>(&mut self, cx: &mut Context<'_>, r: Poll<std::io::Result<T>>) -> Poll<std::io::Result<T>> {
        if r.is_ready() {
            self.full = None;
            return r;
        }
        let (idle, left) = (self.idle, || crate::vitals::on_its_way(self.sock.tcp()));
        let full = self.full.get_or_insert_with(|| Full { until: Box::pin(tokio::time::sleep(idle)), left: left(), more: 3 });
        while full.until.as_mut().poll(cx).is_ready() {
            let now = left();
            match (full.left, now) {
                (Some(was), Some(is)) if is < was => {}
                (_, None) if full.more > 0 => full.more -= 1,
                _ => return Poll::Ready(Err(std::io::ErrorKind::TimedOut.into())),
            }
            full.left = now;
            full.until.as_mut().reset(tokio::time::Instant::now() + idle);
        }
        Poll::Pending
    }
}

enum Sock {
    Plain(TcpStream),
    Secure(Box<TlsStream<TcpStream>>),
}

impl Sock {
    fn tcp(&self) -> &TcpStream {
        match self {
            Sock::Plain(s) => s,
            Sock::Secure(s) => s.get_ref().0,
        }
    }
}

/// The same call on either.
macro_rules! either {
    ($me:expr, $s:ident => $do:expr) => {
        match &mut $me.sock {
            Sock::Plain($s) => $do,
            Sock::Secure($s) => $do,
        }
    };
}

impl AsyncRead for Guest {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        let r = either!(self, s => Pin::new(s).poll_read(cx, buf));
        if r.is_ready() {
            self.place.2.look(self.sock.tcp());
        }
        r
    }
}

impl AsyncWrite for Guest {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<std::io::Result<usize>> {
        let r = either!(self, s => Pin::new(s).poll_write(cx, buf));
        self.taken(cx, r)
    }
    fn poll_write_vectored(mut self: Pin<&mut Self>, cx: &mut Context<'_>, bufs: &[std::io::IoSlice<'_>]) -> Poll<std::io::Result<usize>> {
        let r = either!(self, s => Pin::new(s).poll_write_vectored(cx, bufs));
        self.taken(cx, r)
    }
    fn is_write_vectored(&self) -> bool {
        match &self.sock {
            Sock::Plain(s) => s.is_write_vectored(),
            Sock::Secure(s) => s.is_write_vectored(),
        }
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        let r = either!(self, s => Pin::new(s).poll_flush(cx));
        self.taken(cx, r)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        let r = either!(self, s => Pin::new(s).poll_shutdown(cx));
        self.taken(cx, r)
    }
}

/// What [`read_line`] came to.
#[derive(Debug, PartialEq)]
enum Read {
    Line,
    TooLong,
    End,
}

/// Read on to the line's end, which is left out, but no further than `most`. After [`Read::TooLong`] it can go on with a higher one.
async fn read_line(rd: &mut (impl AsyncBufRead + Unpin), line: &mut Vec<u8>, most: usize) -> std::io::Result<Read> {
    loop {
        let got = rd.fill_buf().await?;
        if got.is_empty() {
            return Ok(if line.is_empty() { Read::End } else { Read::Line });
        }
        let end = got.iter().position(|b| *b == b'\n');
        let n = end.unwrap_or(got.len());
        if line.len() + n > most {
            return Ok(Read::TooLong);
        }
        line.extend_from_slice(&got[..n]);
        rd.consume(n + usize::from(end.is_some()));
        if end.is_some() {
            return Ok(Read::Line);
        }
    }
}

/// The network's edge: the way to the hub, and what only a port has to know.
#[derive(Clone)]
pub struct Net {
    pub(crate) to: Shared,
    /// Web pages allowed to open the WebSocket besides the server's own and its machine's.
    origins: Arc<Vec<String>>,
    /// The names this machine goes by (its host name, and with `.local`), for its own pages.
    names: Arc<Vec<String>>,
    /// The desks that listen on `/sound` (#90); none: there is no `/sound`.
    #[cfg(feature = "sound")]
    desks: Option<Arc<crate::desks::Desks>>,
    /// Where a desk's voice goes (#158).
    #[cfg(feature = "sound")]
    mic: Arc<crate::mic::Mic>,
    /// Which peers are the server's own machine: loopback.
    trusted: fn(IpAddr) -> bool,
    /// How long a connection may stay silent before it is closed.
    idle: Duration,
    guests: Arc<Guests>,
    /// Where each connection to the hub comes from.
    lines: Arc<std::sync::Mutex<HashMap<Id, SocketAddr>>>,
    /// What devices on other computers have the log say when they come and go, since when (#802).
    visits: Arc<std::sync::Mutex<Seldom>>,
    began: Instant,
    /// The box's own key, and its own network, where plain text is taken. None: this is no box, and all is in plain text.
    secure: Option<(Identity, Option<Own>)>,
}

impl Net {
    pub fn new(to: Shared) -> Net {
        Net {
            to,
            origins: Arc::default(),
            names: Arc::new(host_names()),
            #[cfg(feature = "sound")]
            desks: None,
            #[cfg(feature = "sound")]
            mic: Arc::default(),
            trusted: local,
            idle: IDLE,
            guests: Arc::default(),
            lines: Arc::default(),
            visits: Arc::new(std::sync::Mutex::new(Seldom::after(VISITS))),
            began: Instant::now(),
            secure: None,
        }
    }

    /// Close connections silent for `idle` instead of [`IDLE`] (the tests).
    pub fn with_idle(mut self, idle: Duration) -> Net {
        self.idle = idle;
        self
    }

    /// With `/sound` on the WebSocket's port: to `desks` (#90), and from them to `mic` (#158).
    #[cfg(feature = "sound")]
    pub fn with_desks(mut self, desks: Arc<crate::desks::Desks>, mic: Arc<crate::mic::Mic>) -> Net {
        self.desks = Some(desks);
        self.mic = mic;
        self
    }

    /// Which peers count as the server's own machine (loopback; a test can pretend another loopback address is
    /// another computer).
    pub fn with_trusted(mut self, trusted: fn(IpAddr) -> bool) -> Net {
        self.trusted = trusted;
        self
    }

    /// Encrypt (#664): with this key on ports of their own ([`serve_secure`]), and plain text only from this computer and on `plain`.
    pub fn with_secure(mut self, identity: Identity, plain: Option<Own>) -> Net {
        crate::password::attach(&self.to);
        self.secure = Some((identity, plain));
        self
    }

    /// Let browser pages from these origins (`http://host:port`) open the WebSocket too.
    pub fn with_origins(mut self, origins: Vec<String>) -> Net {
        self.origins = Arc::new(origins.iter().map(|o| o.trim_end_matches('/').to_ascii_lowercase()).collect());
        self
    }

    /// Is this one on the server's own machine?
    #[cfg(feature = "mcp")]
    pub(crate) fn trusts(&self, ip: IpAddr) -> bool {
        (self.trusted)(ip)
    }

    #[cfg(feature = "mcp")]
    pub(crate) fn origins(&self) -> &[String] {
        &self.origins
    }

    #[cfg(feature = "mcp")]
    pub(crate) fn names(&self) -> &[String] {
        &self.names
    }

    /// Is this a paired screen's token (#318)? On a box no token is taken there, as MCP is in plain text.
    #[cfg(feature = "mcp")]
    pub(crate) async fn paired(&self, token: &str) -> bool {
        self.secure.is_none() && self.to.paired(token, false).await.is_some()
    }

    /// Is this one (still) at least a `role`: on this machine, or with the token of a screen that is?
    async fn may(&self, peer: Peer, token: &str, role: Role) -> bool {
        (self.trusted)(peer.addr.ip()) || self.to.paired(token, peer.way == Way::Secure).await.is_some_and(|(_, is)| is >= role)
    }

    /// `tcp`: not from a browser, which has no way to that port when it is encrypted.
    async fn connect(&self, peer: Peer, tcp: bool) -> (Id, Rx, Arc<Waiting>) {
        let own = (self.trusted)(peer.addr.ip());
        let new = self.to.connect(|hub| hub.connect_by(own, peer.way == Way::Secure, tcp && peer.way == Way::Secure, &home_of(peer.addr.ip()))).await;
        self.lines.lock().unwrap_or_else(|p| p.into_inner()).insert(new.0, peer.addr);
        new
    }

    fn visits(&self) -> (std::sync::MutexGuard<'_, Seldom>, u64) {
        (self.visits.lock().unwrap_or_else(|p| p.into_inner()), self.began.elapsed().as_millis() as u64)
    }

    /// Into the log, about a connection from `peer`: from another computer not all of it, as anybody can come and go.
    fn say(&self, peer: SocketAddr, what: std::fmt::Arguments) {
        let write = (self.trusted)(peer.ip()) || {
            let (mut visits, now) = self.visits();
            visits.write(now)
        };
        if write {
            eprintln!("{what}");
        }
    }

    /// It has ended: `how`, unless it was OV DJ Engine that closed it.
    async fn disconnect(&self, id: Id, peer: Peer, waiting: &Waiting, how: String) {
        self.lines.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
        self.to.disconnect(id).await;
        match waiting.why.get() {
            Some(why) => self.say(peer.addr, format_args!("#{id} disconnected: closed here, as {why}")),
            None => self.say(peer.addr, format_args!("#{id} disconnected: {how}")),
        }
    }

    /// The connections from other computers, for [`crate::vitals::attach`].
    pub fn reached(&self) -> Vec<Line> {
        let lines = self.lines.lock().unwrap_or_else(|p| p.into_inner());
        let others = lines.iter().filter(|(_, peer)| !(self.trusted)(peer.ip()));
        others.map(|(id, peer)| Line { id: *id, ip: peer.ip().to_canonical(), delay: self.guests.delay(peer) }).collect()
    }

    /// The longest line this one may send now.
    async fn longest(&self, id: Id) -> usize {
        if self.to.let_in(id).await { LINE } else { LINE_BEFORE }
    }

    /// Say that a line is too long, and close the connection when that is sent.
    async fn too_long(&self, id: Id, line: &[u8]) {
        let start = String::from_utf8_lossy(&line[..line.len().min(60)]).into_owned();
        self.to
            .act(|hub, now| {
                let mut out = hub.garbled(id, &start, now);
                out.close.push((id, "it sent a line that is too long"));
                out
            })
            .await;
    }
}

/// Whether the log has the PIN for a new device: yes, unless `OVDJ_PIN_IN_LOG` is `no`, which the kit's package sets.
pub fn pin_in_log() -> bool {
    std::env::var_os("OVDJ_PIN_IN_LOG").is_none_or(|v| v != "no")
}

/// Serve OVCP on both listeners until the process ends: TCP, WebSocket, and the clock (every 50 ms). With `web`,
/// the WebSocket port serves that folder's files on every path but `/ovcp`.
pub async fn serve(s: Net, tcp: TcpListener, ws: TcpListener, web: Option<PathBuf>) -> std::io::Result<()> {
    serve_with(s, tcp, ws, web, Router::new()).await
}

/// As [`serve`], with more routes on the WebSocket's port (Spotify's player page).
pub async fn serve_with(s: Net, tcp: TcpListener, ws: TcpListener, web: Option<PathBuf>, more: Router) -> std::io::Result<()> {
    serve_secure(s, tcp, ws, None, web, more).await
}

/// As [`serve_with`], and encrypted on two more ports, OVCP's and the web's, with the key from [`Net::with_secure`].
pub async fn serve_secure(
    s: Net,
    tcp: TcpListener,
    ws: TcpListener,
    secure: Option<(TcpListener, TcpListener)>,
    web: Option<PathBuf>,
    more: Router,
) -> std::io::Result<()> {
    // Screens from other computers can connect: the operator needs the PIN, so it goes to the log as it changes. Not where there are
    // other ways to see it, as on a kit (#667): a log is kept, and more people read it.
    let in_log = pin_in_log();
    let remote = [&tcp, &ws].iter().any(|l| l.local_addr().is_ok_and(|a| !a.ip().is_loopback()));
    {
        let s = s.clone();
        tokio::spawn(async move {
            let mut every = tokio::time::interval(Duration::from_millis(50));
            let mut shown = None;
            loop {
                every.tick().await;
                let more = {
                    let (mut visits, now) = s.visits();
                    visits.more(now)
                };
                if let Some(n) = more {
                    eprintln!("{n} more lines about devices that came and went in the last minute");
                }
                s.to.act(|hub, now| {
                    if remote {
                        let (pin, left) = hub.pin(now);
                        if pin != shown {
                            match &pin {
                                Some(_) if !in_log => {}
                                Some(p) => eprintln!("pairing PIN for a new device: {p} (for {} min)", left.div_ceil(60_000)),
                                None => eprintln!("pairing closed after wrong PINs; a new PIN in {} min", left.div_ceil(60_000)),
                            }
                            shown = pin;
                        }
                    }
                    hub.tick(now)
                })
                .await;
            }
        });
    }
    let mut app = Router::new().route("/ovcp", get(upgrade)).route("/rcp", get(upgrade_old));
    #[cfg(feature = "sound")]
    if s.desks.is_some() {
        if let Ok(a) = ws.local_addr() {
            s.to.sound_at(a.port()).await;
        }
        app = app.route("/sound", get(sound::upgrade));
    }
    #[cfg(unix)]
    {
        app = app.route("/update", post(update));
    }
    if let Ok(a) = ws.local_addr() {
        s.to.act(|hub, now| hub.web_port(a.port(), now)).await;
    }
    if let Some(dir) = web {
        // a pairing link (#764); it is in capitals in a QR code
        app = app.route("/p/{code}", get(pairing_link)).route("/P/{code}", get(pairing_link));
        app = app.fallback_service(tower_http::services::ServeDir::new(dir));
    }
    let mut app = app.with_state(s.clone()).merge(more);
    let guests = s.guests.clone();
    let only = s.secure.as_ref().map(|(_, own)| *own);
    let door = |port| Door { port, guests: guests.clone(), trusted: s.trusted, only, said: None, idle: s.idle };
    let ports = secure.as_ref().and_then(|(t, w)| Some((t.local_addr().ok()?.port(), w.local_addr().ok()?.port())));
    if s.secure.is_some() {
        // before every way in: in plain text where that is not taken, there is only a page that says so
        let (names, page, shared) = (s.names.clone(), ports.map_or(443, |(_, web)| web), s.clone());
        app = app.layer(axum::middleware::from_fn(move |peer: ConnectInfo<Peer>, req: axum::extract::Request, next: axum::middleware::Next| {
            let (names, s) = (names.clone(), shared.clone());
            async move {
                if peer.0.way != Way::Shut {
                    return next.run(req).await;
                }
                // a pairing link that a phone opened on the wrong network: whoever listens there has its code now (#764)
                let path = req.uri().path();
                let code = path.get(..3).filter(|p| p.eq_ignore_ascii_case("/p/")).map(|_| path[3..].to_string()).filter(|c| crate::line::is_code(c));
                let spoiled = code.is_some();
                if let Some(code) = code {
                    s.to.act(move |hub, _| hub.spoil_link(&code)).await;
                }
                let field = |h| req.headers().get(h).and_then(|v| v.to_str().ok());
                // The page itself is at the encrypted port (#835), by the address and not the name that was typed: a browser remembers its
                // warning and the pairing for each by itself, and the QR codes have the address. Never for good (a 301), as the same name
                // is good in plain text on the box's own Wi-Fi.
                let at = at_encrypted(peer.0.here, field(header::HOST), &names, page);
                if req.uri().path() == "/" && req.method().is_safe() {
                    let head =
                        [(header::LOCATION.as_str(), at.as_str()), ("cache-control", "no-store"), ("connection", "close"), (ONLY_ENCRYPTED, "yes")];
                    return (StatusCode::TEMPORARY_REDIRECT, head).into_response();
                }
                let says = only_encrypted(&at, field(header::ACCEPT_LANGUAGE), spoiled);
                let head = [
                    (header::CONTENT_TYPE.as_str(), "text/html; charset=utf-8"),
                    ("cache-control", "no-store"),
                    ("connection", "close"),
                    (ONLY_ENCRYPTED, "yes"),
                ];
                (StatusCode::FORBIDDEN, head, says).into_response()
            }
        }));
    }
    if let (Some((identity, _)), Some((ovcp, page)), Some((tcp, web))) = (s.secure.clone(), ports, secure) {
        s.to.secure_at(ovcp, page).await;
        tokio::spawn(pages(SecureDoor::new(door(web), identity.clone(), true), app.clone(), s.idle));
        let (s, mut tcp) = (s.clone(), SecureDoor::new(door(tcp), identity, false));
        tokio::spawn(async move {
            loop {
                let (guest, peer) = axum::serve::Listener::accept(&mut tcp).await;
                tokio::spawn(line_by_line(s.clone(), guest, peer));
            }
        });
    }
    let mut tcp = door(tcp);
    tokio::spawn(pages(door(ws), app, s.idle));
    loop {
        let (guest, peer) = axum::serve::Listener::accept(&mut tcp).await;
        if peer.way == Way::Shut {
            // before a word is read
            tcp.say(format_args!("{peer}: not encrypted, and not on the box's own network; closed"));
            continue;
        }
        tokio::spawn(line_by_line(s.clone(), guest, peer));
    }
}

/// Serve `app` to all who come in by `door`, each until it ends. Not with `axum::serve`, which waits for ever: here a request has to be whole
/// up to its body within `idle`, and the next one has to come as soon after it (#864). A WebSocket is no request any more, and has its own limit.
async fn pages(mut door: impl axum::serve::Listener<Io = Guest, Addr = Peer>, app: Router, idle: Duration) {
    loop {
        let (guest, peer) = door.accept().await;
        let app = TowerToHyperService::new(app.clone());
        let each = hyper::service::service_fn(move |mut req: hyper::Request<hyper::body::Incoming>| {
            req.extensions_mut().insert(ConnectInfo(peer));
            hyper::service::Service::call(&app, req)
        });
        tokio::spawn(async move {
            let mut http = hyper::server::conn::http1::Builder::new();
            http.timer(TokioTimer::new()).header_read_timeout(idle);
            // one that ends in the middle, or is silent for too long, is no trouble to tell of
            let _ = http.serve_connection(TokioIo::new(guest), each).with_upgrades().await;
        });
    }
}

/// Serve `app` on a port of its own, in plain text, with the same limits as the others: its connections are counted with theirs (#865).
#[cfg(feature = "mcp")]
pub(crate) async fn beside(s: &Net, port: TcpListener, app: Router) {
    let door = Door { port, guests: s.guests.clone(), trusted: s.trusted, only: None, said: None, idle: s.idle };
    pages(door, app, s.idle).await
}

/// The header by which OV DJ Web knows the page that is there instead of it.
const ONLY_ENCRYPTED: &str = "x-ovdj-only-encrypted";

/// One screen over TCP, encrypted or not.
async fn line_by_line(s: Net, guest: Guest, peer: Peer) {
    let (rd, mut wr) = tokio::io::split(guest);
    let (id, mut rx, waiting) = s.connect(peer, true).await;
    s.say(peer.addr, format_args!("#{id} {peer} connected (TCP{})", if peer.way == Way::Secure { ", encrypted" } else { "" }));
    let w = waiting.clone();
    let writer = tokio::spawn(async move {
        while let Some(Some(text)) = rx.recv().await {
            // what is written may wait in the encryption until it is flushed
            if wr.write_all(text.as_bytes()).await.is_err() || wr.flush().await.is_err() {
                break;
            }
            w.sent(Waiting::size(&text));
        }
        // Closed by the hub (BYE, takeover): the reader ends when the socket does.
        let _ = wr.shutdown().await;
    });
    let how = tokio::select! {
        how = listen(&s, id, rd, &waiting) => how,
        _ = waiting.over.notified() => String::new(),
    };
    s.disconnect(id, peer, &waiting, how).await;
    writer.abort();
}

/// The device ended it, as it should or with its network.
const LEFT: &str = "the device closed it";

/// Nothing was heard for as long as `idle`.
fn silent(s: &Net) -> String {
    format!("closed here, as nothing was heard from it for {} s", s.idle.as_secs())
}

/// A TCP connection's lines, until it ends, is silent, or sends one that is too long: says how it ended.
async fn listen(s: &Net, id: Id, rd: impl AsyncRead + Unpin, waiting: &Waiting) -> String {
    let (mut rd, mut line, mut most) = (BufReader::new(rd), Vec::new(), LINE_BEFORE);
    loop {
        if !waiting.room(s.idle).await {
            return format!("closed here, as it reads nothing of what is sent to it for {} s", s.idle.as_secs());
        }
        match tokio::time::timeout(s.idle, read_line(&mut rd, &mut line, most)).await {
            Ok(Ok(Read::Line)) => {
                match std::str::from_utf8(&line) {
                    Ok(l) => s.to.lines(id, l).await,
                    Err(_) => {
                        let l = String::from_utf8_lossy(&line);
                        s.to.act(|hub, now| hub.garbled(id, l.trim_end_matches('\r'), now)).await;
                    }
                }
                (line, most) = (Vec::new(), LINE_BEFORE);
            }
            Ok(Ok(Read::TooLong)) => {
                let may = s.longest(id).await;
                if most < may {
                    most = may;
                    continue;
                }
                s.too_long(id, &line).await;
                drop(line);
                // What it still sends is read and dropped for a while: closed on it, the connection would end before the answer is there.
                let mut rest = [0; 8192];
                let _ = tokio::time::timeout(Duration::from_secs(1), async { while rd.read(&mut rest).await.is_ok_and(|n| n > 0) {} }).await;
                return String::new();
            }
            Ok(Ok(_)) => return LEFT.into(),
            Ok(Err(e)) => return format!("the connection broke ({e})"),
            Err(_) => return silent(s),
        }
    }
}

async fn upgrade(ws: WebSocketUpgrade, ConnectInfo(peer): ConnectInfo<Peer>, headers: HeaderMap, State(s): State<Net>) -> Response {
    let field = |h| headers.get(h).and_then(|v| v.to_str().ok());
    if !origin_ok(field(header::ORIGIN), field(header::HOST), &s.origins, &s.names) {
        let page = field(header::ORIGIN).unwrap_or("");
        s.say(peer.addr, format_args!("{peer}: WebSocket refused for the web page {page:?} (not this server's; see ovcp.origins)"));
        return (StatusCode::FORBIDDEN, format!("This page may not control {}.\n", ovdj_names::PRODUCT)).into_response();
    }
    let most = if (s.trusted)(peer.addr.ip()) { LINE } else { MESSAGE };
    ws.max_message_size(most).on_upgrade(move |sock| websocket(s, sock, peer))
}

/// A pairing link: the web screen, with the code where a browser sends it no further. Whether the code is good is said when the page uses it,
/// so that a phone's preview of the link does not use it up.
async fn pairing_link(axum::extract::Path(code): axum::extract::Path<String>) -> Response {
    let to = if crate::line::is_code(&code) { format!("/#pair={}", code.to_ascii_uppercase()) } else { "/".into() };
    (StatusCode::SEE_OTHER, [(header::LOCATION, to.as_str()), (header::CACHE_CONTROL, "no-store")]).into_response()
}

/// `POST /update` (#490): the file that updates a kit, from an Admin: `Authorization: Bearer` and its token, or
/// nothing on the kit itself. It is on its way to the kit as it comes, and never whole in memory. The answer is `{"ok":true}`
/// when the kit has taken it, and it waits there until nothing plays; or `{"error":"…"}`, a word that the screens have the text for.
#[cfg(unix)]
async fn update(ConnectInfo(peer): ConnectInfo<Peer>, headers: HeaderMap, State(s): State<Net>, mut body: axum::body::Body) -> Response {
    let field = |h| headers.get(h).and_then(|v| v.to_str().ok());
    let answer = |code: StatusCode, v: serde_json::Value| (code, [(header::CONTENT_TYPE, "application/json")], v.to_string()).into_response();
    let no = |code, why: &str| answer(code, serde_json::json!({"error": why}));
    if !origin_ok(field(header::ORIGIN), field(header::HOST), &s.origins, &s.names) {
        return no(StatusCode::FORBIDDEN, "origin");
    }
    if !s.may(peer, field(header::AUTHORIZATION).and_then(|t| t.strip_prefix("Bearer ")).unwrap_or_default(), Role::Admin).await {
        return no(StatusCode::FORBIDDEN, "not paired");
    }
    let Some(kit) = s.to.kit.get().cloned() else { return no(StatusCode::NOT_IMPLEMENTED, "no kit") };
    eprintln!("{peer} sends an update");
    match crate::kit::take(&kit, &mut body).await {
        Ok(()) => answer(StatusCode::OK, serde_json::json!({"ok": true})),
        Err(why) => {
            eprintln!("the update from {peer} is not taken: {why}");
            // What it still sends is read and dropped for a while: closed on it, the connection would end before the answer is there.
            let rest = async {
                while std::future::poll_fn(|cx| axum::body::HttpBody::poll_frame(Pin::new(&mut body), cx)).await.is_some_and(|f| f.is_ok()) {}
            };
            let _ = tokio::time::timeout(Duration::from_secs(1), rest).await;
            no(if why == "busy" { StatusCode::CONFLICT } else { StatusCode::BAD_REQUEST }, &why)
        }
    }
}

/// `/rcp`, the path before the protocol's new name (#307): screens and scripts made for it work as before.
async fn upgrade_old(ws: WebSocketUpgrade, peer: ConnectInfo<Peer>, headers: HeaderMap, s: State<Net>) -> Response {
    s.say(peer.0.addr, format_args!("{}: uses the old path /rcp; it is /ovcp now", peer.0));
    upgrade(ws, peer, headers, s).await
}

/// A connection from the server's own machine.
fn local(ip: IpAddr) -> bool {
    ip.to_canonical().is_loopback()
}

/// The names this machine goes by: its host name, and the same with `.local` (mDNS).
pub fn host_names() -> Vec<String> {
    let h = std::env::var("COMPUTERNAME").ok().filter(|_| cfg!(windows)).unwrap_or_else(|| {
        std::fs::read_to_string("/proc/sys/kernel/hostname").or_else(|_| std::fs::read_to_string("/etc/hostname")).unwrap_or_default()
    });
    let h = h.trim().trim_end_matches(".local").to_ascii_lowercase();
    if h.is_empty() { Vec::new() } else { vec![format!("{h}.local"), h] }
}

/// Whether a WebSocket from a page of this `Origin` is taken, `Host` being where the browser sent it:
/// - no Origin: not a browser (a desktop screen, a test); pairing covers it;
/// - a page on the server's machine (`localhost`, 127.x, ::1);
/// - a page listed in `ovcp.origins`;
/// - the server's own page (Origin is the Host), when it was reached by an IP address or the machine's own
///   name; any other name could be a web site whose name was pointed at the server (DNS rebinding).
pub fn origin_ok(origin: Option<&str>, host: Option<&str>, allowed: &[String], names: &[String]) -> bool {
    let Some(origin) = origin else { return true };
    let origin = origin.trim_end_matches('/').to_ascii_lowercase();
    if allowed.contains(&origin) {
        return true;
    }
    let Some(authority) = origin.strip_prefix("http://").or_else(|| origin.strip_prefix("https://")) else { return false };
    let name = hostname(authority);
    let ip = name.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>().ok();
    if name == "localhost" || name.ends_with(".localhost") || ip.is_some_and(local) {
        return true;
    }
    let same = host.is_some_and(|h| h.eq_ignore_ascii_case(authority));
    same && (ip.is_some() || names.iter().any(|n| n == name))
}

/// Whether a request to this `Host` is for this machine: by an address, `localhost`, or one of its own names. Another name could be a
/// web site's, pointed here (DNS rebinding).
#[cfg(feature = "mcp")]
pub(crate) fn host_ok(host: Option<&str>, names: &[String]) -> bool {
    let Some(host) = host else { return false };
    let name = hostname(host).to_ascii_lowercase();
    name == "localhost" || name.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>().is_ok() || names.contains(&name)
}

/// One screen over WebSocket: what the hub has for it goes out as one text message per turn.
async fn websocket(s: Net, sock: WebSocket, peer: Peer) {
    let (id, rx, waiting) = s.connect(peer, false).await;
    s.say(peer.addr, format_args!("#{id} {peer} connected (WebSocket)"));
    let how = tokio::select! {
        how = talk(&s, id, sock, rx, &waiting) => how,
        // also while it waits for the screen to take a message
        _ = waiting.over.notified() => String::new(),
    };
    s.disconnect(id, peer, &waiting, how).await;
}

/// A WebSocket's messages, both ways: says how it ended.
async fn talk(s: &Net, id: Id, mut sock: WebSocket, mut rx: Rx, waiting: &Waiting) -> String {
    let mut heard = tokio::time::Instant::now();
    loop {
        tokio::select! {
            m = sock.recv() => {
                heard = tokio::time::Instant::now();
                match m {
                    Some(Ok(Message::Text(t))) if t.len() > LINE_BEFORE && t.len() > s.longest(id).await => s.too_long(id, t.as_bytes()).await,
                    Some(Ok(Message::Text(t))) => s.to.lines(id, t.as_str()).await,
                    Some(Ok(Message::Close(_))) => return LEFT.into(),
                    Some(Err(e)) => return format!("the connection broke ({e})"),
                    None => return "the connection broke".into(),
                    Some(Ok(_)) => {} // ping, pong and binary: nothing for OVCP, but the screen is there
                }
            }
            _ = tokio::time::sleep_until(heard + s.idle) => {
                return silent(s);
            }
            l = rx.recv() => match l {
                Some(Some(text)) => {
                    let bytes = Waiting::size(&text);
                    if let Err(e) = sock.send(Message::Text(text.into())).await {
                        return format!("the connection broke ({e})");
                    }
                    waiting.sent(bytes);
                }
                _ => {
                    let _ = sock.send(Message::Close(None)).await;
                    return String::new();
                }
            },
        }
    }
}

/// `/sound` (#90): sound between the box and a desk, on a connection of its own, so that a command never waits behind sound.
///
/// The desk's first message is text, `{"token": "…"}`: the token it was paired with, with full rights (on the server's own
/// machine any or none will do). The answer is `{"ok":true}`, or `{"error":"…"}` and the end. Then it gets the headphones' mix,
/// in binary messages ([`ovdj_link::kind`]).
///
/// With `"voice":true` in the first message (and `"name"`, for one without a token) the connection is for talking to the arena
/// (#158) instead: see [`sound::voice`].
#[cfg(feature = "sound")]
mod sound {
    use super::*;
    use ovdj_link::{kind, message, parse};
    use serde_json::{Value, json};
    use tokio::sync::mpsc;

    /// The most packets under way. More would only wait in the network's queues, and be late: they are left out instead.
    const UNDER_WAY: u32 = 15;
    /// A desk that is not heard from for this long is gone.
    const GONE: Duration = Duration::from_secs(5);
    /// Talking without a sound for this long, and it is over: the music must not stay low for a desk that has crashed.
    const MUTE: Duration = Duration::from_millis(300);

    pub async fn upgrade(ws: WebSocketUpgrade, ConnectInfo(peer): ConnectInfo<Peer>, headers: HeaderMap, State(s): State<Net>) -> Response {
        let field = |h| headers.get(h).and_then(|v| v.to_str().ok());
        if !origin_ok(field(header::ORIGIN), field(header::HOST), &s.origins, &s.names) {
            return (StatusCode::FORBIDDEN, format!("This page may not listen to {}.\n", ovdj_names::PRODUCT)).into_response();
        }
        ws.max_message_size(16 * 1024).on_upgrade(move |sock| desk(s, sock, peer))
    }

    async fn desk(s: Net, mut sock: WebSocket, peer: Peer) {
        let Some(desks) = s.desks.clone() else { return };
        let first = tokio::time::timeout(GONE, sock.recv()).await;
        let Ok(Some(Ok(Message::Text(t)))) = &first else { return };
        let first = serde_json::from_str::<Value>(t.as_str()).unwrap_or_default();
        let token = first["token"].as_str().unwrap_or_default().to_string();
        // talking is a Volunteer's too; what the headphones hear is the DJ's
        let role = if first["voice"] == true { Role::Volunteer } else { Role::Dj };
        if !s.may(peer, &token, role).await {
            let _ = sock.send(Message::Text(r#"{"error":"not paired"}"#.into())).await;
            let _ = sock.send(Message::Close(None)).await;
            return;
        }
        if sock.send(Message::Text(r#"{"ok":true}"#.into())).await.is_err() {
            return;
        }
        if first["voice"] == true {
            let paired = s.to.paired(&token, peer.way == Way::Secure).await.map(|(name, _)| name);
            let who = paired.or(first["name"].as_str().map(String::from)).unwrap_or_else(|| "A desk".into());
            return voice(s, sock, peer, &token, &who).await;
        }
        eprintln!("{peer} listens over the network");
        let (tx, mut rx) = mpsc::channel(4);
        let _here = desks.join(move |p| {
            let _ = tx.try_send(p.clone());
        });
        let mut heard = tokio::time::Instant::now();
        let mut every = tokio::time::interval(Duration::from_secs(1));
        // the first packet not sent yet, and the first one the desk does not have
        let (mut next, mut has) = (0u32, None::<u32>);
        loop {
            tokio::select! {
                m = sock.recv() => match m {
                    Some(Ok(Message::Binary(b))) => {
                        heard = tokio::time::Instant::now();
                        if let Some((kind::HAS, n, _)) = parse(&b) {
                            has = Some(n.wrapping_add(1));
                        }
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                    Some(Ok(_)) => {}
                },
                Some(p) = rx.recv() => {
                    // before its first answer it has what came before the first packet
                    let has = *has.get_or_insert(p.0);
                    if next.wrapping_sub(has) as i32 >= UNDER_WAY as i32 {
                        continue;
                    }
                    let m = message(kind::LISTEN, p.0, &p.1);
                    // a network that takes nothing at all holds this up: not for longer than a desk may be silent
                    match tokio::time::timeout(GONE, sock.send(Message::Binary(m.into()))).await {
                        Ok(Ok(())) => next = p.0.wrapping_add(1),
                        _ => break,
                    }
                }
                _ = every.tick() => {
                    if heard.elapsed() > GONE || !s.may(peer, &token, Role::Dj).await {
                        break;
                    }
                }
            }
        }
        eprintln!("{peer} no longer listens");
    }

    /// A desk's voice. It asks with `{"talk":true,"duck":0.2}` (and `"channel":n`, else the first), and gets `{"talk":true}`: the
    /// music is down, and what it sends from then on ([`kind::VOICE`]) is heard. Or `{"talk":false,"by":"…"}`: someone else talks.
    /// Every packet is answered with how long until it is heard ([`kind::HEARD`]). `{"talk":false}` ends it, and so does a desk
    /// that is gone, forgotten, or silent for 300 ms (then it is told `{"talk":false}`): the music comes back.
    pub async fn voice(s: Net, mut sock: WebSocket, peer: Peer, token: &str, who: &str) {
        s.mic.want();
        let Ok(mut dec) = opusic_c::Decoder::new(opusic_c::Channels::Mono, opusic_c::SampleRate::Hz48000) else { return };
        let mut pcm = [0f32; 5760];
        let (mut heard, mut spoke) = (tokio::time::Instant::now(), tokio::time::Instant::now());
        let (mut talks, mut next) = (false, None::<u32>);
        let mut every = tokio::time::interval(Duration::from_millis(50));
        let mut looks = 0u32;
        loop {
            let say = tokio::select! {
                m = sock.recv() => {
                    heard = tokio::time::Instant::now();
                    match m {
                        Some(Ok(Message::Text(t))) => {
                            let v = serde_json::from_str::<Value>(t.as_str()).unwrap_or_default();
                            match v["talk"].as_bool() {
                                Some(true) if !talks => {
                                    let duck = v["duck"].as_f64().unwrap_or(0.2).clamp(0.0, 1.0);
                                    let channel = v["channel"].as_u64().and_then(|c| u32::try_from(c).ok()).filter(|c| *c > 0);
                                    let mut r = Ok(());
                                    s.to.act(|hub, now| {
                                        let (out, x) = hub.talk_start(who, channel, duck, now);
                                        r = x;
                                        out
                                    })
                                    .await;
                                    talks = r.is_ok();
                                    (spoke, next) = (tokio::time::Instant::now(), None);
                                    // each packet builds on the one before: both ends start afresh with each press
                                    let _ = dec.reset();
                                    Some(match r {
                                        Ok(()) => {
                                            eprintln!("{who} ({peer}) talks to the arena");
                                            json!({"talk": true})
                                        }
                                        Err(by) => json!({"talk": false, "by": by}),
                                    }.to_string())
                                }
                                Some(false) if talks => {
                                    talks = false;
                                    s.to.act(|hub, now| hub.talk_end(who, now)).await;
                                    None
                                }
                                _ => None,
                            }
                        }
                        Some(Ok(Message::Binary(b))) => {
                            if let (true, Some((kind::VOICE, n, opus))) = (talks, parse(&b)) {
                                spoke = heard;
                                // up to two left out on the way: Opus fills them in
                                let missed = next.map_or(0, |x| n.wrapping_sub(x));
                                for _ in 0..if missed <= 2 { missed } else { 0 } {
                                    if let Ok(k) = dec.decode_float_to_slice(&[], &mut pcm[..480], false) {
                                        s.mic.say(&pcm[..k]);
                                    }
                                }
                                next = Some(n.wrapping_add(1));
                                if let Ok(k) = dec.decode_float_to_slice(opus, &mut pcm, false) {
                                    s.mic.say(&pcm[..k]);
                                }
                                let late = s.mic.late().map_or(u32::MAX, |d| d.as_micros() as u32);
                                let m = message(kind::HEARD, n, &late.to_le_bytes());
                                if sock.send(Message::Binary(m.into())).await.is_err() {
                                    break;
                                }
                            }
                            None
                        }
                        Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                        Some(Ok(_)) => None,
                    }
                }
                _ = every.tick() => {
                    looks += 1;
                    if heard.elapsed() > GONE || (looks.is_multiple_of(20) && !s.may(peer, token, Role::Volunteer).await) {
                        break;
                    }
                    (talks && spoke.elapsed() > MUTE).then(|| r#"{"talk":false}"#.to_string())
                }
            };
            if let Some(t) = say {
                if talks && spoke.elapsed() > MUTE {
                    talks = false;
                    eprintln!("{who} ({peer}) went silent: the music comes back");
                    s.to.act(|hub, now| hub.talk_end(who, now)).await;
                }
                if sock.send(Message::Text(t.into())).await.is_err() {
                    break;
                }
            }
        }
        if talks {
            s.to.act(|hub, now| hub.talk_end(who, now)).await;
        }
    }
}

/// The address that wrong PINs are counted for: of IPv6 the network, as one device has all the addresses there.
fn home_of(ip: IpAddr) -> String {
    match ip.to_canonical() {
        IpAddr::V4(a) => a.to_string(),
        IpAddr::V6(a) => {
            let [a, b, c, d, ..] = a.segments();
            format!("{a:x}:{b:x}:{c:x}:{d:x}::/64")
        }
    }
}

/// TCP keepalive on an accepted socket: the system notices a peer that is gone even when nothing is sent.
fn keepalive(sock: &tokio::net::TcpStream) {
    let ka = socket2::TcpKeepalive::new().with_time(Duration::from_secs(5)).with_interval(Duration::from_secs(2));
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    let ka = ka.with_retries(3);
    if let Err(e) = socket2::SockRef::from(sock).set_tcp_keepalive(&ka) {
        eprintln!("TCP keepalive: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: RP-31.
    #[test]
    fn which_web_pages_may_open_the_websocket() {
        let allowed = vec!["http://scoreboard.lan:8080".to_string()];
        let names = vec!["rink-pc.local".to_string(), "rink-pc".to_string()];
        let ok = |o: Option<&str>, h: Option<&str>| origin_ok(o, h, &allowed, &names);
        // Not a browser.
        assert!(ok(None, Some("10.0.0.5:5271")));
        // The server's own page, by address or by its own name.
        assert!(ok(Some("http://10.0.0.5:5271"), Some("10.0.0.5:5271")));
        assert!(ok(Some("http://[fd00::5]:5271"), Some("[fd00::5]:5271")));
        assert!(ok(Some("http://Rink-PC.local:5271"), Some("rink-pc.local:5271")));
        // Pages on the server's machine.
        assert!(ok(Some("http://localhost:8080"), Some("127.0.0.1:5271")));
        assert!(ok(Some("http://127.0.0.1:3000"), Some("127.0.0.1:5271")));
        assert!(ok(Some("http://[::1]:3000"), Some("[::1]:5271")));
        // The allow-list.
        assert!(ok(Some("http://scoreboard.lan:8080/"), Some("10.0.0.5:5271")));
        // Another web site, a page that pretends to be the server by its name, a file, a sandbox.
        assert!(!ok(Some("https://example.com"), Some("10.0.0.5:5271")));
        assert!(!ok(Some("http://evil.example:5271"), Some("evil.example:5271")), "DNS rebinding");
        assert!(!ok(Some("http://10.0.0.6:5271"), Some("10.0.0.5:5271")));
        assert!(!ok(Some("null"), Some("10.0.0.5:5271")));
        assert!(!ok(Some("file://"), Some("10.0.0.5:5271")));
        assert!(!ok(Some("http://10.0.0.5:5271"), None));
    }

    /// Requirements: RP-28.
    #[test]
    fn loopback_is_local() {
        assert!(local("127.0.0.1".parse().unwrap()));
        assert!(local("::1".parse().unwrap()));
        assert!(local("::ffff:127.0.0.1".parse().unwrap()));
        assert!(!local("192.168.1.20".parse().unwrap()));
    }
}
