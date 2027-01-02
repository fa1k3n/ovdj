//! The way to the hub for every edge (#461): the hub and its lock, the clock, and who gets which line. What the hub gives back goes out
//! from here in the order the hub made it, the sound's instructions and every screen's lines alike. It knows no edge: what an edge
//! does for the hub, it hands in at the start.
//!
//! A command that waits on another site (`MATCH GAMES`) runs beside the connection's later commands, with a
//! time limit, so it never holds them up; its reply comes when it is done (use `REQ` to match replies).
//!
//! What waits for a connection that does not read has a limit (#358): one that goes over is closed; the others and the music go on.

use std::collections::HashMap;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use tokio::sync::{Mutex, Notify, mpsc};

use crate::audio::Audio;
use crate::door::Turn;
use crate::hub::{Done, Hub, Id, Job, JobOp, Out};
use crate::line::Role;

/// The longest a lookup on another site may hold a command (`MATCH GAMES`).
pub const LOOKUP: Duration = Duration::from_secs(8);
/// With this much waiting for a connection, its next command waits too...
const FULL: usize = 1 << 20;
/// ...and with this much, of events too, it is closed: it does not read.
const BEHIND: usize = 6 << 20;

/// What waits for a connection to read it.
#[derive(Default)]
pub(crate) struct Waiting {
    bytes: AtomicUsize,
    /// Some of it has gone.
    went: Notify,
    /// Too much: close it.
    pub over: Notify,
    /// Why OV DJ Engine closed it, if it did (#1024).
    pub why: std::sync::OnceLock<&'static str>,
}

impl Waiting {
    /// As much as this takes: the text, and about what it is kept in.
    pub fn size(text: &str) -> usize {
        text.len() + 64
    }

    pub fn sent(&self, bytes: usize) {
        self.bytes.fetch_sub(bytes, Ordering::Relaxed);
        self.went.notify_one();
    }

    /// Until there is room for one more reply; false when nothing is read for as long as `idle`.
    pub async fn room(&self, idle: Duration) -> bool {
        while self.bytes.load(Ordering::Relaxed) > FULL {
            if tokio::time::timeout(idle, self.went.notified()).await.is_err() {
                return false;
            }
        }
        true
    }
}

/// A connection's lines for one turn, each with its end; `None` closes it.
pub(crate) type Rx = mpsc::UnboundedReceiver<Option<String>>;

/// The way to a connection.
struct Tx {
    to: mpsc::UnboundedSender<Option<String>>,
    waiting: Arc<Waiting>,
}

/// Where the audio instructions go: the sound edge, or a print.
pub type AudioOut = Arc<dyn Fn(&Audio) + Send + Sync>;

/// Where the hub's Spotify jobs go: the Spotify edge, which answers through [`Hub::spotify_done`].
pub type JobOut = Arc<dyn Fn(Job) + Send + Sync>;

/// Where what went wrong is told ([`crate::notice`]).
pub type NoticeOut = Arc<dyn Fn(ovdj_names::Message) + Send + Sync>;

/// What a line waits for before it runs, if it does: it is asked of every line, and does nothing until it is awaited.
pub type Lookup = Arc<dyn Fn(&str) -> Option<Pin<Box<dyn Future<Output = ()> + Send>>> + Send + Sync>;

/// The hub and the connections, shared by every edge.
#[derive(Clone)]
pub struct Shared {
    hub: Arc<Mutex<Hub>>,
    senders: Arc<std::sync::Mutex<HashMap<Id, Tx>>>,
    audio: AudioOut,
    jobs: Arc<std::sync::OnceLock<JobOut>>,
    waves: Arc<std::sync::OnceLock<JobOut>>,
    network: Arc<std::sync::OnceLock<JobOut>>,
    passwords: Arc<std::sync::OnceLock<JobOut>>,
    /// Where a kit is asked ([`crate::kit`]); none: this is no kit.
    pub(crate) kit: Arc<std::sync::OnceLock<Arc<std::path::Path>>>,
    notices: Arc<std::sync::OnceLock<NoticeOut>>,
    lookup: Arc<std::sync::OnceLock<Lookup>>,
    t0: Instant,
}

impl Shared {
    pub fn new(hub: Hub, audio: AudioOut) -> Shared {
        Shared {
            hub: Arc::new(Mutex::new(hub)),
            senders: Arc::default(),
            audio,
            jobs: Arc::default(),
            waves: Arc::default(),
            network: Arc::default(),
            passwords: Arc::default(),
            kit: Arc::default(),
            notices: Arc::default(),
            lookup: Arc::default(),
            t0: Instant::now(),
        }
    }

    /// Where the Spotify jobs go, once (the Spotify edge). Without it the hub makes none: Spotify is `off`.
    pub fn set_jobs(&self, f: JobOut) {
        let _ = self.jobs.set(f);
    }

    /// Where the jobs on the files go, once ([`crate::wave`]). Without it `WAVEFORM` and `THUMBNAIL` answer 501.
    pub fn set_waves(&self, f: JobOut) {
        let _ = self.waves.set(f);
    }

    /// Where a kit's `NETWORK` goes, once ([`crate::kit`]).
    pub fn set_network(&self, f: JobOut) {
        let _ = self.network.set(f);
    }

    /// Where the slow work on the engine's password goes, once ([`crate::password`]): only a box has one.
    pub fn set_passwords(&self, f: JobOut) {
        let _ = self.passwords.set(f);
    }

    /// Who is told when something goes wrong, once. Without it nobody is.
    pub fn set_notices(&self, f: NoticeOut) {
        let _ = self.notices.set(f);
    }

    /// What some lines wait for before they run, once (the day's games, [`crate::feed_fetch`]). Without it none waits.
    pub fn set_lookup(&self, f: Lookup) {
        let _ = self.lookup.set(f);
    }

    /// The hub's clock, in ms.
    pub fn now(&self) -> u64 {
        self.t0.elapsed().as_millis() as u64
    }

    /// Run something on the hub and send what comes out. The hub stays locked until it is sent, so the audio
    /// instructions and every screen's lines go out in the order the hub made them.
    pub async fn act(&self, f: impl FnOnce(&mut Turn, u64) -> Out) {
        let mut hub = self.hub.lock().await;
        let mut out = f(&mut Turn::on(&mut hub), self.now());
        let own: Vec<Job> = out
            .jobs
            .extract_if(.., |j| {
                matches!(
                    j.op,
                    JobOp::Waveform(..)
                        | JobOp::Thumbnail(_)
                        | JobOp::Network(_)
                        | JobOp::Update(_)
                        | JobOp::OutputLevel(_)
                        | JobOp::PlayLog(..)
                        | JobOp::Password(_)
                        | JobOp::NewPassword(_)
                )
            })
            .collect();
        for j in own {
            if let JobOp::PlayLog(op, log) = &j.op {
                let (s, op, log) = (self.clone(), op.clone(), log.clone());
                tokio::spawn(async move {
                    let done = tokio::task::spawn_blocking(move || crate::hub::read_log(&op, &log)).await.unwrap_or(Done::Refused(500));
                    // Sent as every answer is, and without a job of its own.
                    s.answer(j, done).await;
                });
                continue;
            }
            let to = match j.op {
                JobOp::Network(_) | JobOp::Update(_) | JobOp::OutputLevel(_) => &self.network,
                JobOp::Password(_) | JobOp::NewPassword(_) => &self.passwords,
                _ => &self.waves,
            };
            match to.get() {
                Some(f) => f(j),
                None => {
                    let more = hub.spotify_done(j, Done::Refused(501), self.now());
                    out.lines.extend(more.lines);
                    out.audio.extend(more.audio);
                }
            }
        }
        for a in &hub.for_the_edge(std::mem::take(&mut out.audio)) {
            (self.audio)(a);
        }
        for j in out.jobs {
            match self.jobs.get() {
                Some(f) => f(j),
                None => eprintln!("spotify: no Spotify edge for {:?}", j.op),
            }
        }
        if let Some(f) = self.notices.get() {
            out.notices.drain(..).for_each(|n| f(n));
        }
        let mut senders = self.senders.lock().unwrap_or_else(|p| p.into_inner());
        let mut each: Vec<(Id, String)> = Vec::new();
        for (id, line) in out.lines {
            let at = each.iter().position(|(i, _)| *i == id).unwrap_or_else(|| {
                each.push((id, String::new()));
                each.len() - 1
            });
            each[at].1.push_str(&line);
            each[at].1.push_str("\r\n");
        }
        for (id, mut text) in each {
            text.shrink_to_fit();
            if let Some(tx) = senders.get(&id) {
                if tx.waiting.bytes.fetch_add(Waiting::size(&text), Ordering::Relaxed) > BEHIND {
                    let _ = tx.waiting.why.set("it does not read what is sent to it");
                    tx.waiting.over.notify_one();
                    senders.remove(&id);
                    continue;
                }
                let _ = tx.to.send(Some(text));
            }
        }
        for (id, why) in out.close {
            if let Some(tx) = senders.get(&id) {
                let _ = tx.waiting.why.set(why);
                let _ = tx.to.send(None);
            }
        }
    }

    /// What [`crate::hub::read_log`] found. A future of a named type, as [`Shared::act`] would be one within itself.
    fn answer(&self, job: Job, done: Done) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(self.act(|hub, now| hub.spotify_done(job, done, now)))
    }

    /// The name and rights of the screen that this token is of.
    pub(crate) async fn paired(&self, token: &str, secure: bool) -> Option<(String, Role)> {
        self.hub.lock().await.paired(token, secure).map(|(name, role)| (name.to_string(), role))
    }

    /// Whether this connection may do more than pair.
    pub(crate) async fn let_in(&self, id: Id) -> bool {
        self.hub.lock().await.let_in(id)
    }

    /// Sound goes to and from the desks at this port.
    pub(crate) async fn sound_at(&self, port: u16) {
        self.hub.lock().await.sound_port = Some(port);
    }

    /// Devices may come encrypted, at these ports.
    pub(crate) async fn secure_at(&self, ovcp: u16, web: u16) {
        self.hub.lock().await.secure_ports = Some((ovcp, web));
    }

    /// A new connection, `as_what` the hub takes it for.
    pub(crate) async fn connect(&self, as_what: impl FnOnce(&mut Turn) -> Id) -> (Id, Rx, Arc<Waiting>) {
        let (to, rx) = mpsc::unbounded_channel();
        let waiting = Arc::<Waiting>::default();
        let id = as_what(&mut Turn::on(&mut *self.hub.lock().await));
        self.senders.lock().unwrap_or_else(|p| p.into_inner()).insert(id, Tx { to, waiting: waiting.clone() });
        (id, rx, waiting)
    }

    pub(crate) async fn disconnect(&self, id: Id) {
        self.hub.lock().await.disconnect(id);
        self.senders.lock().unwrap_or_else(|p| p.into_inner()).remove(&id);
    }

    /// Lines from a screen, one at a time; empty lines are skipped.
    pub(crate) async fn lines(&self, id: Id, text: &str) {
        for l in text.split('\n').map(|l| l.trim_end_matches('\r')).filter(|l| !l.trim().is_empty()) {
            // `MATCH GAMES` reads the site first (unless the list is fresh; only for a screen that may ask), outside
            // the hub and beside this connection's later commands, so a slow site holds up nothing else.
            if let Some(first) = self.lookup.get().and_then(|f| f(l))
                && self.hub.lock().await.allowed(id, l)
            {
                let (s, l) = (self.clone(), l.to_string());
                tokio::spawn(async move {
                    if tokio::time::timeout(LOOKUP, first).await.is_err() {
                        eprintln!("#{id}: the lookup took over {} s", LOOKUP.as_secs());
                    }
                    s.act(|hub, now| hub.line(id, &l, now)).await;
                });
                continue;
            }
            self.act(|hub, now| hub.line(id, l, now)).await;
        }
    }
}
