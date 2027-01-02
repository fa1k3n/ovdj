//! The hub: between the screens' lines and the core. It reads lines, answers in OVCP's framing, remembers the
//! replies to each screen's `REQ` IDs for 60 seconds (a resent command runs once), keeps who is subscribed to
//! what with each one's `seq`, and counts `rev` over all changes. No I/O of its own: an edge hands it lines and
//! the time and sends back what it returns, and the disk is behind a [`Store`] (after every change the state is
//! handed to it; the SESSION commands read and write sessions through it).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::Arc;

use ovdj_names::{Message, msg};
use serde_json::{Map, Value, json};

use crate::core::{Audio, ClipInfo, Core, Event, Fx, MediaChange, Reply, Run, is_spotify, streams, track_json};
use crate::feed;
use crate::game::{Format, Game, Given, TimeAdapter};
use crate::gametype;
use crate::grid::Grid;
use crate::health::{self, Health};
use crate::instance::Saved;
use crate::lately::Lately;
use crate::line::{
    self, Addr, AutomationOp, Command, GameTypeOp, LaneOp, NetworkOp, OutputLevel, PairWith, PasswordOp, Refusal, Secret, ServiceOp, SessionOp,
    ShowWhat, StreamingOp, Then, Topic, UpdateOp, UserOp, Uses, VenueOp,
};
use crate::loan;
use crate::pair::{self, LogIn, PairError, Pairing, Role, Shut};
use crate::playlog::{self, Clock, PlayLog, PlayLogOp, Stamp};
use crate::ports::{self, Host, Led, Scripts};
use crate::seldom::Seldom;
use crate::state::{self, MemStore, SavedMatch};
use crate::venues::{self, Venues};
use crate::why;
use crate::words::{Source, Vitals};

// What an edge that keeps things has to know of the rules' own: the disk is behind these (disk.rs, #462).
pub use crate::playlog::{LogFile, LogStore};
pub use crate::state::{SessionFile, State, Store, slug};

pub type Id = u64;

/// How long a reply to a `REQ` ID is remembered.
pub const REMEMBER_MS: u64 = 60_000;

/// What to send, and to whom. Lines go out in this order; a client's lines never interleave a `101` and its JSON.
#[derive(Debug, Default)]
pub struct Out {
    pub lines: Vec<(Id, String)>,
    pub audio: Vec<Audio>,
    /// Connections to close, and why, for the log (#1024).
    pub close: Vec<(Id, &'static str)>,
    /// Work for the Spotify edge; its answer comes back through [`Hub::spotify_done`].
    pub jobs: Vec<Job>,
    /// What went wrong, for [`crate::server::Shared::set_notices`] (#404).
    pub notices: Vec<Message>,
}

/// What the OVR edge is to read ([`Hub::follows`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Follows {
    pub source: Source,
    /// None: nothing.
    pub game: Option<String>,
    /// Goes up with each change of game, also when it is the same one again.
    pub switches: u64,
    pub lineup: bool,
    /// It has begun, as far as its site has said.
    pub begun: bool,
}

/// A command that waits for Spotify: the reply goes to `client` once the Spotify edge is done.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub client: Id,
    pub req: Option<String>,
    /// The command's name, for the reply.
    pub name: String,
    pub op: JobOp,
}

#[derive(Clone, Debug, PartialEq)]
pub enum JobOp {
    /// On a box (#733), and so in the next: for this paired device, with the key made of its token.
    Login(Option<(String, spotify::Key)>),
    Code(String, Option<String>),
    Logout,
    /// The Client ID of the owner's Spotify app.
    App(String),
    /// Keep the login over a restart, encrypted with its key, or no longer: only for the device that it belongs to.
    Keep(Option<(String, spotify::Key)>, bool),
    /// No reply: this device is connected, and its kept login can be opened.
    Here(String, spotify::Key),
    /// No reply: this device is not paired any more, or anew, and has only these tokens left.
    Gone(String, Vec<String>),
    /// No reply: nobody has used the login for long.
    Over(Message),
    /// Fetch Widevine, on a computer whose browser does not bring it (#511).
    Module,
    Link(String),
    /// The Spotify tracks a file may be (#176).
    Find(spotify::Wanted),
    /// A Spotify track's length (and title) before `then` can run: the Web API's answer is kept in the media index.
    Length {
        clip: String,
        then: Command,
    },
    /// A Spotify track's length, kept in the media index, with no reply: a game type loaded it (#49).
    Learn(String),
    /// How loud a file is along its length (#94), for [`crate::server::Shared::set_waves`], not for Spotify.
    Waveform(String, Option<(u64, u64)>),
    /// The picture in a file, by the same edge.
    Thumbnail(String),
    /// A kit's network (#147), for [`crate::server::Shared::set_network`].
    Network(NetworkOp),
    /// Install a kit's update, or not now (#490), by the same way.
    Update(UpdateOp),
    /// How loud a box's sound card is (#736), by the same way.
    OutputLevel(OutputLevel),
    /// What reads the play log (#232): off the hub, as a log of years takes a while to check.
    PlayLog(PlayLogOp, LogFile),
    /// Is this the engine's password (#763)? For [`crate::handle::Shared::set_passwords`]: it takes a while, on purpose.
    Password(Tried),
    /// Another password, as it is to be kept.
    NewPassword(NewPassword),
}

/// Another password, and whose.
#[derive(Clone, Debug, PartialEq)]
pub struct NewPassword {
    pub new: Secret,
    /// The one before, and what it is compared with, when its user changes it.
    pub old: Option<(Secret, pair::Hashed)>,
    pub whose: Whose,
    /// The address that asked: the try at the old one is counted there.
    pub from: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Whose {
    /// The first Admin's (#763).
    Engine,
    /// Of a user that is to be made.
    New(String, Role),
    User(String),
}

/// Somebody tries the password, or that of this user, to pair a screen of this name.
#[derive(Clone, Debug, PartialEq)]
pub struct Tried {
    pub password: Secret,
    pub against: pair::Hashed,
    pub name: String,
    pub user: Option<String>,
}

/// What the Spotify edge gives back for a job.
#[derive(Clone, Debug, PartialEq)]
pub enum Done {
    Ok,
    /// The sign-in page.
    Url(String),
    Tracks(Vec<spotify::Track>),
    /// What a kit says of its network.
    Json(Value),
    /// What is kept of a password.
    Hashed(pair::Hashed),
    /// The tracks a file may be, the likeliest first: only suggestions, so none is kept.
    Found(Vec<spotify::Found>),
    /// A file's waveform: evenly along it, 0 to 100.
    Peaks(Vec<u8>),
    /// A file's picture (JPEG or PNG), in base64.
    Picture(String),
    /// The reply's code: 403 (not a Spotify link, or not the login's address), 404 (nothing found), 503 (Spotify
    /// cannot be reached, or is not logged in, or no Spotify app is set up).
    Refused(u16),
    /// The same, and why.
    Because(u16, Message),
}

/// Reads the play log for a [`JobOp::PlayLog`]; takes a while for a log of years, so off the hub.
pub fn read_log(op: &PlayLogOp, log: &LogFile) -> Done {
    playlog::read(op, log).map_or_else(Done::Refused, Done::Json)
}

/// Spotify's status as OVCP sends it (#39: a streaming service's, with `"service":"spotify"`): every field there,
/// null when unknown.
pub fn spotify_json(s: &spotify::Status) -> Value {
    let mut v = json!({"service": "spotify", "state": s.state, "user": s.user, "text": null, "url": s.url, "redirect": s.redirect, "sim": s.sim,
        "app": s.app, "device": s.device, "keep": s.keep});
    if let (Some(t), Some(v)) = (&s.text, v.as_object_mut()) {
        t.put("text", v);
    }
    v
}

struct Client {
    name: Option<String>,
    /// What it may do (#846); None: it has not paired.
    role: Option<Role>,
    /// On the server's own machine: it needs no pairing, and is an Admin whatever is said of its name.
    trusted: bool,
    /// Its connection is encrypted (#664).
    secure: bool,
    /// By the port that only OV DJ Desktop uses: a browser has no way to it. The password is taken only there (#763).
    desk: bool,
    /// The address it comes from, for those who guess; empty where it is not known.
    from: String,
    /// It has said HELLO without being paired: somebody stands there and wants to be let in.
    asks: bool,
    /// The paired screen it is, by its token.
    screen: Option<String>,
    /// What opens the Spotify login that this screen keeps here, made from its token (#733).
    key: Option<spotify::Key>,
    topics: HashSet<Topic>,
    seq: u64,
    /// Its refusals carry the message's ID (RP-147).
    ids: bool,
    /// It has had what `HEALTH` begins with.
    healthy: bool,
    /// Its device was forgotten: the connection is being closed, and what it still sends is not done.
    over: bool,
}

/// A command with a `REQ` whose reply comes with [`Hub::spotify_done`]: sent again meanwhile it does not run twice, and the
/// reply goes to the connection it was sent on last.
struct Waiting {
    /// The screen, as `replies` has it.
    key: String,
    req: String,
    /// The connection the job names, and the one to answer.
    asked: Id,
    answer: Id,
}

/// The game as the scripts last heard of it.
#[derive(Default)]
struct Seen {
    running: Option<bool>,
    period: u32,
    /// The period is over.
    ended: bool,
    clock: Option<String>,
    /// The most that OVR has had, home and away: a goal that is taken back and comes again is not a new one.
    goals: (u32, u32),
    penalties: (usize, usize),
    timeouts: (u32, u32),
    fouls: (usize, usize),
    /// Every penalty and foul there has been: by the site's id, and by when it was and on whom.
    ids: HashSet<String>,
    marks: HashSet<String>,
}

/// What the scripts reach: the hub, while its automation is out of it.
struct Reach<'a> {
    hub: &'a mut Hub,
    out: &'a mut Out,
}

impl Host for Reach<'_> {
    fn send(&mut self, line: &str, led: &Led) -> Result<String, String> {
        let r = line::parse(line);
        let cmd = match r.cmd {
            Err(Refusal::Unknown) => return Err("400 ERROR".into()),
            Err(e) => return Err(format!("{} {} ERROR", e.code(), r.name)),
            // no screen, so nobody to answer by a tag
            Ok(cmd) if r.req.is_some() || !cmd.for_scripts() => {
                return Err(format!("503 {} FAILED", if r.name.is_empty() { "REQ" } else { &r.name }));
            }
            Ok(cmd) => cmd,
        };
        let mut fx = Fx::default();
        self.hub.led = led.clone();
        let mut reply = self.hub.told(NOBODY, &None, &r.name, cmd, self.hub.at, &mut fx, self.out).into_iter();
        self.hub.send(fx, self.out);
        self.hub.led = Led::new();
        match reply.next() {
            Some(l) if !l.starts_with('2') => Err(l),
            // none: Spotify is asked first, and then it is done
            _ => Ok(reply.filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n")),
        }
    }

    fn arm(&mut self, from: Addr, then: Then) -> Result<bool, String> {
        self.hub.core.arm(from, then).map_err(|code| format!("{code} PLAY ERROR"))
    }

    fn state(&mut self) -> Value {
        self.hub.for_scripts()
    }

    fn buses(&self) -> Vec<u32> {
        self.hub.core.arena().map(|(c, _)| *c).collect()
    }
}

/// Among what happened: the lanes are others. No script hears it.
const LANES: &str = "lanes";
/// Among what happened: a lane was told to hand over by a command or a file, and the automation is to have it.
const THEN: &str = "then";
/// Among what happened: a lane was taken away.
const REMOVED: &str = "removed";
/// Among what happened: a lane's song ended and handed over.
const HANDED: &str = "handed";
/// No connection has this number.
const NOBODY: Id = 0;

/// A game that has not moved for so long is not on: no intermission is longer.
const BREAK: u64 = 30 * 60_000;

pub struct Hub {
    /// What the arena hears in a live session (#232).
    plays: PlayLog,
    clock: Clock,
    /// The clock by hand as the game has it while it goes, and the wall clock then, ms (#459).
    going: Option<((u64, u64), u64)>,
    /// The hub's time in this step.
    at: u64,
    /// Open to the start, the session files and the tests. The edges use the methods: what is changed past the hub, no screen is
    /// told and nobody saves (#463).
    pub core: Core,
    pub game: Game,
    clients: BTreeMap<Id, Client>,
    next: Id,
    rev: u64,
    /// Per screen (its HELLO name, else its connection): REQ ID → the reply's lines and when.
    replies: HashMap<String, HashMap<String, (Vec<String>, u64)>>,
    /// The commands with a `REQ` that wait for an edge's answer.
    waiting: Vec<Waiting>,
    last_time: u64,
    /// Spotify's status, as the Spotify edge last said; `off` without one.
    spotify: Value,
    loan: loan::Watch,
    /// The network of a portable kit (#147), without its password; null on every other server.
    network: Value,
    /// A kit's update (#490), as `ovdj-update` tells it: null when this is no kit.
    update: Value,
    /// How loud a box's sound card is (#736); None when this is no box.
    output_level: Option<OutputLevel>,
    /// The game's period and clock at the last tick, and when they last moved, ms on the wall clock: a game is on (`quiet`).
    game_clock: Option<(u32, Option<String>)>,
    game_moved: Option<u64>,
    /// What the wall clock is ahead of the time that the computer has been on, ms: another number, and somebody set it (#585).
    ahead: Option<i64>,
    /// It was set, and the scripts are to hear of it.
    clock_set: bool,
    /// The streaming tracks whose cover was looked up since the start (#82): each is asked once.
    art_asked: std::collections::HashSet<String>,
    store: Box<dyn Store>,
    /// The state last handed to the store.
    saved: String,
    /// The session loaded or saved last, and the fingerprint of its show then.
    session: Option<String>,
    base: String,
    /// The session's name and "unsaved changes" as the screens last heard.
    told: (Option<String>, bool),
    told_private: bool,
    /// The match's values as last set by hand (OVR's are not saved).
    manual: SavedMatch,
    /// How long the tracks suggested last are, ms, until one is confirmed; never kept.
    found: BTreeMap<String, u64>,
    /// The last warning for the operator (a damaged file, a failed save), until the server restarts.
    warning: Option<Message>,
    /// The paired screens and the PIN.
    pub pairing: Pairing,
    /// The time when `now` was 0, seconds since 1970; 0 when nobody said ([`Hub::born`]).
    born: u64,
    /// Unix seconds at the hub's time 0, for when a screen was last seen.
    pub epoch: u64,
    /// How many songs each lane was told to start (`Audio::Start`): the sound edge counts them too, so a report
    /// about a song that has since been replaced is known for what it is.
    takes: HashMap<Addr, u64>,
    /// The file the venue (the channels) came from, for `setup` in the state; None: no file.
    pub setup_file: Option<String>,
    /// The folder of the venue's own scripts, to show (#335).
    pub scripts_folder: Option<String>,
    automation: Box<dyn Scripts>,
    /// What the scripts are still to hear, and what led to it.
    happened: VecDeque<(&'static str, Value, Led)>,
    /// What led to the command of a script that is being done; empty for all others.
    led: Led,
    /// The scripts are being called: [`Hub::automation`] is not in its place, so the state is not saved until they are done.
    automating: bool,
    unsaved: bool,
    /// What the scripts are to hear is being told.
    telling: bool,
    /// The lanes that are heard, as the scripts were last told, and the previews, which they are not told of.
    sounding: BTreeSet<String>,
    previews: BTreeSet<String>,
    seen: Seen,
    /// The minute on the clock on the wall.
    minute: String,
    /// The automation was reached, so the screens may have something to hear; and so have its scripts.
    touched: bool,
    new_scripts: bool,
    /// The instances as the screens last heard.
    told_automation: Value,
    /// The alerts told, with when they go.
    told_alerts: BTreeMap<String, (u64, Value)>,
    /// The port where sound goes to and from the desks (`/sound`, #90), when it does: HELLO tells it.
    pub sound_port: Option<u16>,
    /// The ports for encrypted connections, OVCP's and the web's: only on a box (#664).
    pub secure_ports: Option<(u16, u16)>,
    /// Pairings refused, for the log (#802).
    refused: Seldom,
    /// Who has paired in the last minute.
    lately: Lately,
    /// It is said that wrong passwords have closed that way in.
    told_shut: Option<(String, bool)>,
    /// The lanes that play what a Volunteer started.
    volunteers: HashSet<Addr>,
    /// The press that waits for its song ([`crate::core::Coming`]) is a Volunteer's.
    coming_is_a_volunteers: bool,
    /// The web port, where a kit's update is sent (`POST /update`, #490).
    web_port: Option<u16>,
    health: Health,
    /// The songs that a device has started and that are not heard yet: by lane the take, when, and from where in the song.
    pressed: HashMap<Addr, (u64, u64, u64)>,
}

impl Hub {
    /// A hub with its state in memory only (tests, and trying it by hand); see [`Hub::with_store`].
    pub fn new(core: Core, automation: Box<dyn Scripts>) -> Hub {
        let mut h = Hub {
            core,
            game: Game::default(),
            clients: BTreeMap::new(),
            next: 1,
            rev: 0,
            replies: HashMap::new(),
            waiting: Vec::new(),
            last_time: 0,
            spotify: spotify_json(&spotify::Status::off("Engine plays no Spotify")),
            loan: loan::Watch::default(),
            network: Value::Null,
            update: Value::Null,
            output_level: None,
            game_clock: None,
            game_moved: None,
            ahead: None,
            clock_set: false,
            art_asked: Default::default(),
            store: Box::new(MemStore::default()),
            saved: String::new(),
            session: None,
            base: String::new(),
            told: (None, false),
            told_private: false,
            plays: PlayLog::new(LogFile::default(), &Stamp::utc(0)).0,
            clock: Box::new(Stamp::utc),
            going: None,
            at: 0,
            manual: SavedMatch::default(),
            found: BTreeMap::new(),
            warning: None,
            pairing: Pairing::fixed(),
            born: 0,
            epoch: 0,
            takes: HashMap::new(),
            setup_file: None,
            scripts_folder: None,
            automation,
            happened: VecDeque::new(),
            led: Led::new(),
            automating: false,
            unsaved: false,
            telling: false,
            sounding: BTreeSet::new(),
            previews: BTreeSet::new(),
            seen: Seen::default(),
            minute: String::new(),
            touched: false,
            new_scripts: false,
            told_automation: json!([]),
            told_alerts: BTreeMap::new(),
            sound_port: None,
            secure_ports: None,
            refused: Seldom::after(5),
            lately: Lately::new(REMEMBER_MS),
            told_shut: None,
            volunteers: HashSet::new(),
            coming_is_a_volunteers: false,
            web_port: None,
            health: Health::default(),
            pressed: HashMap::new(),
        };
        h.base = state::fingerprint(&h.show());
        h
    }

    /// What the time was, seconds since 1970, when `now` was 0: for when a track was first seen (#134).
    pub fn born(mut self, unix: u64) -> Hub {
        self.born = unix;
        self
    }

    /// Other times than hours for a box's Spotify login, ms (the tests).
    pub fn with_loan(mut self, idle: u64, away: u64) -> Hub {
        self.loan = loan::Watch::within(idle, away);
        self
    }

    pub fn plays(&self) -> &PlayLog {
        &self.plays
    }

    /// The time on the wall, for the play log; before [`Hub::with_store`].
    pub fn with_clock(mut self, clock: Clock) -> Hub {
        self.clock = clock;
        self.ahead = None;
        self
    }

    /// Keep the state and the sessions in `store`.
    pub fn with_store(mut self, store: Box<dyn Store>) -> Hub {
        self.store = store;
        let (plays, bad) = PlayLog::new(self.store.play_log(), &(self.clock)(0));
        self.plays = plays;
        if let Some(e) = bad {
            self.warn(msg!("playlog.problem", why = e));
        }
        // A damaged file: nobody is paired, and the operator is told.
        match self.store.screens().and_then(|json| json.map(|j| self.pairing.load(&j)).unwrap_or(Ok(false))) {
            // Twice, as the file before is kept as a backup: the tokens are to be in neither (#667).
            Ok(true) => {
                for _ in 0..2 {
                    if let Err(e) = self.store.put_screens(self.pairing.to_json()) {
                        self.warn(msg!("save.failed", why = e));
                        break;
                    }
                }
            }
            Ok(false) => {}
            Err(e) => {
                self.warn(msg!("pairing.unreadable", why = e));
            }
        }
        // The streaming tracks learned before (#42). Losing them costs only lookups again: no warning for the
        // operator, a line in the log.
        let tracks = self.store.tracks().and_then(|j| j.map(|j| serde_json::from_str::<state::Tracks>(&j).map_err(|e| e.to_string())).transpose());
        match tracks {
            Ok(Some(t)) => {
                for t in t.tracks.into_iter().filter(|t| is_spotify(&t.clip)) {
                    self.core.media.entry(t.clip).or_insert(ClipInfo {
                        length: t.length,
                        title: t.title,
                        artist: t.artist,
                        art: t.art,
                        added: t.added,
                        ..Default::default()
                    });
                }
            }
            Ok(None) => {}
            Err(e) => eprintln!("the streaming tracks learned before are not read: {e}"),
        }
        // The files' Spotify tracks (#176). They were confirmed by hand: the operator is told when they are lost.
        let matches = self.store.matches().and_then(|j| j.map(|j| serde_json::from_str::<state::Matches>(&j).map_err(|e| e.to_string())).transpose());
        match matches {
            Ok(m) => {
                let m = m.unwrap_or_default();
                (self.core.matches, self.core.other) = (m.matches, m.other);
            }
            Err(e) => {
                self.warn(msg!("matches.unreadable", why = e));
            }
        }
        let venues = self.store.venues().and_then(|j| j.map(|j| serde_json::from_str::<Venues>(&j).map_err(|e| e.to_string())).transpose());
        match venues {
            Ok(v) => self.core.venues = v.unwrap_or_default(),
            Err(e) => {
                self.warn(msg!("venues.unreadable", why = e));
            }
        }
        self.core.venues_changed(&mut Fx::default());
        self
    }

    /// Every streaming track known, by title (then artist, then clip): `STREAMING TRACKS` (#42).
    fn streaming_tracks(&self) -> Vec<state::SavedTrack> {
        let mut v: Vec<state::SavedTrack> = self
            .core
            .media
            .iter()
            .filter(|(c, _)| is_spotify(c))
            .map(|(c, i)| state::SavedTrack {
                clip: c.clone(),
                title: i.title.clone(),
                artist: i.artist.clone(),
                length: i.length,
                art: i.art.clone(),
                added: i.added,
            })
            .collect();
        let key = |t: &state::SavedTrack| (t.title.as_deref().unwrap_or("").to_lowercase(), t.artist.as_deref().unwrap_or("").to_lowercase());
        v.sort_by(|a, b| key(a).cmp(&key(b)).then_with(|| a.clip.cmp(&b.clip)));
        v
    }

    /// Pair with these: the operating system's random bytes in the server.
    pub fn with_pairing(mut self, pairing: Pairing) -> Hub {
        let screens = self.pairing.to_json();
        self.pairing = pairing;
        self.pairing.load(&screens).expect("our own JSON");
        self
    }

    fn wall(&self, now: u64) -> u64 {
        self.epoch + now / 1000
    }

    fn save_screens(&mut self, out: &mut Out) {
        if let Err(e) = self.store.put_screens(self.pairing.to_json()) {
            self.warn_into(msg!("save.failed", why = e), out);
        }
    }

    /// Start from a saved state, nothing playing. Gives the audio instructions for its levels and curves.
    pub fn restore(&mut self, st: state::State) -> Vec<Audio> {
        let lost = state::channels_missing(&self.core, &st.show);
        if !lost.is_empty() {
            let list = lost.iter().map(u32::to_string).collect::<Vec<_>>().join(", ");
            self.warn(match lost.len() {
                1 => msg!("state.channel_left_out", channel = list),
                _ => msg!("state.channels_left_out", channels = list),
            });
        }
        let mut audio = state::apply_mixer(&mut self.core, &st.mixer);
        audio.extend(state::apply_master(&mut self.core, st.master));
        audio.extend(state::apply_pfl(&mut self.core, st.pfl));
        let adapters = st.adapters();
        self.game.formats = st.formats.clone();
        self.core.points = st.points;
        self.core.sponsors = st.sponsors.into_iter().filter(|(_, n)| crate::line::sponsor(n)).collect();
        (self.core.check, self.core.uncovered) = (st.check, st.uncovered);
        for (old, now) in st.renamed {
            self.core.renamed.entry(old).or_insert(now);
        }
        audio.extend(state::apply_gains(&mut self.core, &st.gains));
        audio.extend(state::apply_levels(&mut self.core, st.levels));
        audio.extend(state::apply_show(&mut self.core, &st.show));
        // Without any saved, they stay as the server was started (`default.toml`, `--ovr`).
        let site = st.adapters.as_ref().map(|a| a.source);
        if let Some(a) = adapters {
            (self.game.gametime, self.game.matchdata) = a;
        }
        if let Some(s) = self.game.gametime.and_then(TimeAdapter::source).or(self.game.matchdata).or(site) {
            self.game.start_on(s);
        }
        state::apply_match(&mut self.game, &st.show.match_);
        // the scoreboard's input is gone from `default.toml`
        if self.game.gametime == Some(TimeAdapter::Gpio) && self.game.board.is_none() {
            self.game.gametime = None;
        }
        self.manual = st.show.match_.clone();
        self.game_moved = st.moved;
        self.game.begun = st.begun && self.game.game.is_some();
        if let Some(s) = &st.said {
            self.game.said_before(s.said());
        }
        // The clock by hand went when the server stopped, and the game has gone on since (#459).
        if let Some((wall, said)) = st.going.filter(|_| !self.game.by_site() || !self.game.connected) {
            let away = (self.clock)(self.at).ms.saturating_sub(wall);
            let on = self.game.go_on(said, away);
            self.warn(if on { msg!("game.clock_went_on") } else { msg!("game.clock_stands") });
        }
        self.see_game(true);
        // Before the scripts are told: what they do is saved at once, and then with the session's name (#375).
        (self.session, self.base) = (st.session, st.base);
        self.with_automation(&mut Out::default(), |a, h, now, at| a.replace(&st.show.automation, h, now, at));
        self.thens(None);
        self.automate(&mut Out::default());
        self.told = (self.session.clone(), self.modified());
        // what was read of a clock by hand is written over at the next change, or the next start would tell of it again
        self.saved = if st.going.is_some() { String::new() } else { self.state_json() };
        audio
    }

    /// Tell every screen something the operator should know (topic STATE), and keep it in the state.
    pub fn warn(&mut self, message: Message) -> Out {
        let mut out = Out::default();
        self.warn_into(message, &mut out);
        out
    }

    fn warn_into(&mut self, message: Message, out: &mut Out) {
        eprintln!("warning: {message}");
        self.warning = Some(message.clone());
        self.rev += 1;
        let mut body = Map::new();
        message.put("message", &mut body);
        let e = Event { name: "WARNING", topic: Topic::State, body };
        self.broadcast(&e, true, out);
    }

    /// Write the state to disk now: before the server stops, and what plays ends with it.
    pub fn flush(&mut self) {
        self.plays.end_all("SERVER STOPPED", self.at, &(self.clock)(self.at));
        self.store.flush();
    }

    /// The show as it is: what a session holds.
    fn show(&mut self) -> state::Show {
        if !self.game.by_site() || !self.game.connected || self.game.time_set {
            self.manual = SavedMatch {
                game: self.game.game.clone(),
                score: self.game.time.score,
                period: self.game.time.period,
                clock: self.game.time.clock.clone(),
                span: self.game.time.span,
                clock_set: self.game.clock_set && self.game.time.span.is_some(),
                ..SavedMatch::default()
            };
        } else {
            self.manual.game = self.game.game.clone();
        }
        self.manual.source = self.manual.game.as_ref().map(|_| self.game.source).unwrap_or_default();
        let saved = |t: &Option<crate::feed::Team>| t.as_ref().map(state::SavedTeam::from);
        (self.manual.home, self.manual.away) = (saved(&self.game.hand.0), saved(&self.game.hand.1));
        self.manual.format = Some(&self.game.format).filter(|f| **f != Format::default()).cloned();
        state::Show { automation: self.automation.saved(), ..state::show(&self.core, &self.manual) }
    }

    /// The show's fingerprint. A clock by hand that has gone on by itself is no change of anybody's: it counts as when it was
    /// started (#477).
    fn print(&mut self) -> String {
        let mut show = self.show();
        if let Some(from) = &self.game.from {
            show.match_.clock = Some(from.clone());
        }
        state::fingerprint(&show)
    }

    fn modified(&mut self) -> bool {
        self.print() != self.base
    }

    /// When the clock by hand was started, on the wall clock, and what it said then: read once for each start, so that the state
    /// is the same for as long as it goes.
    fn going(&mut self) -> Option<(u64, u64)> {
        let is = self.game.going();
        if is != self.going.map(|g| g.0) {
            self.going = is.map(|g| (g, (self.clock)(self.at).ms.saturating_sub(self.at.saturating_sub(g.0))));
        }
        self.going.map(|((_, said), wall)| (wall, said))
    }

    fn state_json(&mut self) -> String {
        let st = state::State {
            version: state::VERSION,
            session: self.session.clone(),
            base: self.base.clone(),
            mixer: state::mixer(&self.core),
            master: (self.core.main != 1.0).then_some(self.core.main),
            pfl: state::pfl(&self.core),
            adapters: Some(state::SavedAdapters { gametime: self.game.gametime, matchdata: self.game.matchdata, source: self.game.source }),
            going: self.going(),
            moved: self.game_moved,
            begun: self.game.begun,
            said: state::SavedSaid::from(&self.game.last_said()),
            formats: self.game.formats.clone(),
            ovr: None,
            points: self.core.points.clone(),
            gains: self.core.gains.clone(),
            sponsors: self.core.sponsors.clone(),
            levels: self.core.levels.clone(),
            check: self.core.check.clone(),
            uncovered: self.core.uncovered.clone(),
            renamed: self.core.renamed.clone(),
            show: self.show(),
        };
        serde_json::to_string_pretty(&st).expect("the state as JSON")
    }

    /// After a change: the state to the store when it is new, and `SESSION` when the session's name or "unsaved
    /// changes" is news.
    fn persist(&mut self, out: &mut Out) {
        if self.automating {
            self.unsaved = true;
            return;
        }
        let json = self.state_json();
        if json != self.saved {
            self.saved = json.clone();
            self.store.put_state(json);
        }
        let now = (self.session.clone(), self.modified());
        if now != self.told || self.plays.private() != self.told_private {
            (self.told, self.told_private) = (now, self.plays.private());
            self.rev += 1;
            let e = Event { name: "SESSION", topic: Topic::State, body: self.session_json().as_object().expect("object").clone() };
            self.broadcast(&e, true, out);
        }
    }

    fn session_json(&mut self) -> Value {
        let mut v = json!({"name": self.session, "modified": self.modified()});
        if self.plays.private() {
            v["private"] = true.into();
        }
        v
    }

    /// The whole state, as SUBSCRIBE and INFO give it.
    fn full_state(&mut self, now: u64) -> Map<String, Value> {
        let mut state = match self.core.info(None, now) {
            Ok(Value::Object(m)) => m,
            _ => Map::new(),
        };
        self.game.state(&mut state);
        state.insert("session".into(), self.session_json());
        state.insert("warning".into(), Value::Null);
        if let Some(w) = &self.warning {
            w.put("warning", &mut state);
        }
        state.insert("streaming".into(), self.streaming_json());
        state.insert("setup".into(), self.setup_json());
        state.insert("network".into(), self.network.clone());
        state.insert("update".into(), self.update.clone());
        state.insert("outputlevel".into(), self.output_level.map_or(Value::Null, |l| json!({"level": l.word()})));
        // left out when there is none
        if !self.automation.is_empty() {
            state.insert("automation".into(), self.automation.json());
        }
        let alerts = self.automation.alerts(now);
        if !alerts.is_empty() {
            state.insert("alerts".into(), alerts.into_iter().map(|a| alert_as_of(a, now)).collect());
        }
        state
    }

    /// Every streaming service's status by its name, as `STREAMING` and the state give it (only Spotify is built).
    fn streaming_json(&self) -> Value {
        json!({"spotify": self.spotify})
    }

    /// The venue as the server read it: the file, and what to tell the operator when it set up no channels.
    fn setup_json(&self) -> Value {
        let file = self.setup_file.as_deref().unwrap_or("default.toml");
        let mut v = Map::from_iter([("file".to_string(), json!(self.setup_file)), ("message".to_string(), Value::Null)]);
        if self.core.channels.is_empty() {
            msg!("setup.no_channels", file = file).put("message", &mut v);
        }
        v.into()
    }

    /// A screen on the server's own machine: trusted.
    pub fn connect(&mut self) -> Id {
        self.connect_from(true)
    }

    /// A screen from another computer (not `trusted`) may do nothing until it is paired.
    pub fn connect_from(&mut self, trusted: bool) -> Id {
        self.connect_by(trusted, false, false, "")
    }

    /// The same, over an encrypted connection or not, as a token may be good for one of them alone; and from which address.
    pub fn connect_by(&mut self, trusted: bool, secure: bool, desk: bool, from: &str) -> Id {
        let id = self.next;
        self.next += 1;
        self.clients.insert(
            id,
            Client {
                name: None,
                role: trusted.then_some(Role::Admin),
                trusted,
                secure,
                desk,
                from: from.into(),
                asks: false,
                screen: None,
                key: None,
                topics: HashSet::new(),
                seq: 0,
                ids: false,
                healthy: false,
                over: false,
            },
        );
        id
    }

    /// A program that shows a paired screen's token with every request (MCP, #318): that screen's rights. It does not take
    /// the screen's place, as HELLO would. None: no screen has that token.
    #[cfg(feature = "mcp")]
    pub fn connect_paired(&mut self, token: &str) -> Option<Id> {
        let (name, role) = self.pairing.screen(token, false).map(|s| (s.name.clone(), s.role))?;
        let id = self.connect_from(false);
        let c = self.clients.get_mut(&id)?;
        c.role = Some(role);
        c.screen = Some(name);
        Some(id)
    }

    /// Is this one let in: trusted, or paired?
    pub fn let_in(&self, id: Id) -> bool {
        self.clients.get(&id).is_some_and(|c| c.role.is_some())
    }

    /// Whether this screen may send this line now (lines that do not parse are answered by the hub).
    pub fn allowed(&self, id: Id, text: &str) -> bool {
        match line::parse(text).cmd {
            Ok(cmd) => self.clients.get(&id).is_some_and(|c| may(c, &cmd).is_ok()),
            Err(_) => true,
        }
    }

    pub fn disconnect(&mut self, id: Id) {
        self.clients.remove(&id);
        self.replies.remove(&format!("#{id}"));
    }

    /// Whose remembered replies these are. A paired screen never has those of one on the server's own machine, whatever it is called.
    fn key(&self, id: Id) -> String {
        match self.clients.get(&id).and_then(|c| Some((c.name.as_deref()?, c.trusted))) {
            Some((n, trusted)) => key_of(n, trusted),
            None => format!("#{id}"),
        }
    }

    /// One line from a screen.
    pub fn line(&mut self, id: Id, text: &str, now: u64) -> Out {
        self.request(id, line::parse(text), now)
    }

    /// A line that was no text (not UTF-8), with what could not be read replaced: refused as any that is not understood (#361).
    pub fn garbled(&mut self, id: Id, text: &str, now: u64) -> Out {
        let r = line::parse(text);
        self.request(id, line::Request { cmd: Err(Refusal::Unknown), ..r }, now)
    }

    fn request(&mut self, id: Id, r: line::Request, now: u64) -> Out {
        let mut out = self.tick(now);
        if self.clients.get(&id).is_none_or(|c| c.over) {
            return out;
        }
        // What it may not do now it is not told either, though it was answered when it might (#855).
        let refused = r.cmd.as_ref().ok().and_then(|cmd| self.may_not(id, &r.name, cmd));
        if refused.is_some() && r.cmd.as_ref().is_ok_and(|cmd| cmd.needs() == Some(Role::Admin)) && self.refused.write(now) {
            eprintln!("refused to {}: {}, which is for an Admin", self.who(id), r.name);
        }
        if let Some(req) = r.req.as_ref().filter(|_| refused.is_none()) {
            let key = self.key(id);
            if let Some((lines, _)) = self.replies.get(&key).and_then(|m| m.get(req)) {
                // A resend: the same reply, and the command does not run again.
                out.lines.extend(lines.iter().map(|l| (id, l.clone())));
                return out;
            }
            if let Some(w) = self.waiting.iter_mut().find(|w| w.key == key && w.req == *req) {
                w.answer = id;
                return out;
            }
            if matches!(r.cmd, Ok(Command::Pair(_)))
                && let Some(lines) = self.paired_lately(id, req, &r.text)
            {
                out.lines.extend(lines.into_iter().map(|l| (id, l)));
                return out;
            }
        }
        let pairs = matches!(r.cmd, Ok(Command::Pair(_)));
        let mut fx = Fx::default();
        let (told, health) = (out.audio.len(), matches!(&r.cmd, Ok(Command::Subscribe(t)) if t.contains(&Topic::Health)));
        let (mut asked, mut was) = (None, None);
        let mut reply: Vec<String> = match r.cmd {
            Err(Refusal::Unknown) => vec!["400 ERROR".into(), r.text.clone()],
            Err(e) => {
                let words = line::split(&r.text).filter(|_| e == Refusal::Bad);
                let reply = match words.and_then(|w| why::misread(&r.name, w.get(1..)?)) {
                    Some(why) => self.refused(id, e.code(), &r.name, why),
                    None => format!("{} {} ERROR", e.code(), r.name),
                };
                vec![reply]
            }
            Ok(_) if refused.is_some() => refused.into_iter().collect(),
            Ok(cmd) => {
                (asked, was) = (Some(cmd.clone()), self.core.coming.clone());
                if let Some(what) = of_the_box(&cmd) {
                    eprintln!("{what}, by {}", self.who(id));
                }
                self.told(id, &r.req, &r.name, cmd, now, &mut fx, &mut out)
            }
        };
        if reply.is_empty() {
            // Waiting for Spotify: the reply comes with `spotify_done`.
            if let Some(req) = r.req {
                self.waiting.push(Waiting { key: self.key(id), req, asked: id, answer: id });
            }
            return out;
        }
        let done = reply[0].starts_with('2');
        // What a command says of itself never makes a line more (#363).
        for l in reply.iter_mut().filter(|l| l.contains(char::is_control)) {
            *l = l.replace(char::is_control, " ");
        }
        if let Some(req) = &r.req {
            reply[0] = format!("RES {req} {}", reply[0]);
            let key = self.key(id);
            self.replies.entry(key).or_default().insert(req.clone(), (reply.clone(), now));
            if pairs && done {
                let c = &self.clients[&id];
                self.lately.keep(req, &r.text, &c.from, c.secure, &reply, now);
            }
        }
        out.lines.extend(reply.into_iter().map(|l| (id, l)));
        self.send(fx, &mut out);
        if let Some(cmd) = asked.filter(|_| done) {
            self.started_by(id, &cmd, was, &out.audio[told..]);
        }
        for a in &out.audio[told..] {
            if let Audio::Start { lane, clip, from, .. } = a
                && !streams(clip)
            {
                self.pressed.insert(*lane, (self.takes.get(lane).copied().unwrap_or(0), now, *from));
            }
        }
        if health && let Some(c) = self.clients.get_mut(&id).filter(|c| c.topics.contains(&Topic::Health)) {
            c.healthy = false;
            self.tell_health(false, &mut out);
        }
        self.persist(&mut out);
        out
    }

    /// The answer when this screen may not send this: `503` when it has not paired, as the spec's LOCK refuses a command, and `403` with the
    /// role it takes (#846).
    fn may_not(&self, id: Id, name: &str, cmd: &Command) -> Option<String> {
        let c = self.clients.get(&id)?;
        let Err(needs) = may(c, cmd) else {
            return match cmd {
                _ if c.role != Some(Role::Volunteer) => None,
                Command::Stop { addr, .. } if !self.a_volunteers(*addr) => Some(self.refused(id, 403, name, msg!("refused.not_a_volunteers"))),
                Command::Play { addr, clip: Some(clip), .. } if !self.scorers(*addr, clip) => Some(self.refused(id, 403, name, needs_role(Role::Dj))),
                _ => None,
            };
        };
        Some(if c.role.is_none() { format!("503 {name} FAILED") } else { self.refused(id, 403, name, needs_role(needs)) })
    }

    /// Whether a Volunteer may stop this lane: what plays there, waits there or is on its way was started by one, or there is nothing. The
    /// headphones are never one's.
    fn a_volunteers(&self, lane: Addr) -> bool {
        lane.channel != line::PFL
            && (!self.core.busy(lane) || self.volunteers.contains(&lane))
            && (!self.core.on_its_way(lane) || self.coming_is_a_volunteers)
    }

    /// Whether this is the song of a player in a goal-song automation that is on, for this lane (#402).
    fn scorers(&self, lane: Addr, clip: &str) -> bool {
        let (lane, all) = (lane.to_string(), self.automation.json());
        all.as_array().into_iter().flatten().filter(|i| i["script"] == "goal-song" && i["on"] == true).any(|i| {
            let of = |side: &str| {
                i["params"][side] == lane.as_str()
                    && i["params"][format!("{side}_players")].as_array().is_some_and(|all| all.iter().any(|p| p["clip"] == clip))
            };
            of("home") || of("away")
        })
    }

    /// Whose the songs are that a screen's command started: a Volunteer stops only what a Volunteer did. `was` is what was on its way
    /// before it. A song that waits to sound (#418) is not the lane's yet: what it is to take the place of plays on.
    fn started_by(&mut self, id: Id, cmd: &Command, was: Option<crate::core::Coming>, audio: &[Audio]) {
        let volunteer = self.clients.get(&id).is_some_and(|c| c.role == Some(Role::Volunteer));
        let pressed = if let Command::Play { addr, .. } = cmd { Some(*addr) } else { None };
        if self.core.coming != was {
            self.coming_is_a_volunteers = volunteer;
        } else if pressed.is_some_and(|a| self.core.on_its_way(a)) {
            self.coming_is_a_volunteers &= volunteer; // pressed again, by a DJ: the DJ's
        }
        // it plays already and nothing starts: a DJ who presses it has it from now on, a Volunteer does not
        if let Some(lane) = pressed.filter(|_| !volunteer) {
            self.mark(lane, false);
        }
        // what comes back when a lane is stopped is whose it was
        if matches!(cmd, Command::Stop { .. }) {
            return;
        }
        for a in audio {
            match a {
                Audio::Start { lane, .. } => self.mark(*lane, volunteer),
                Audio::Resume { lane, .. } if Some(*lane) == pressed => self.mark(*lane, volunteer),
                _ => {}
            }
        }
    }

    fn mark(&mut self, lane: Addr, volunteer: bool) {
        if volunteer {
            self.volunteers.insert(lane);
        } else {
            self.volunteers.remove(&lane);
        }
    }

    /// [`Hub::run`], and a refusal that is a code alone gets its reason (#372).
    #[allow(clippy::too_many_arguments)]
    fn told(&mut self, id: Id, req: &Option<String>, name: &str, cmd: Command, now: u64, fx: &mut Fx, out: &mut Out) -> Vec<String> {
        // these say themselves what is wrong, and what they hold can be long
        if matches!(cmd, Command::GameType(_) | Command::Venue(VenueOp::Import(_)) | Command::Automation(_)) {
            return self.run(id, req, name, cmd, now, fx, out);
        }
        let mut reply = self.run(id, req, name, cmd.clone(), now, fx, out);
        if let Some(head) = reply.first_mut() {
            let code = head.split(' ').next().and_then(|c| c.parse().ok()).filter(|c| *c >= 400);
            let bare = head.ends_with(&format!(" {name} ERROR")) || head.ends_with(&format!(" {name} FAILED"));
            if let Some(why) = code.filter(|_| bare).and_then(|c| why::refused(&self.core, &cmd, c)) {
                let ids = self.clients.get(&id).is_some_and(|c| c.ids);
                *head = format!("{head} {}", if ids { Value::from(why).to_string() } else { why.to_string() });
            }
        }
        reply
    }

    /// A refusal with its reason: in words, or as `{"id":…,"values":{…},"text":…}` for a screen that asked for it (`MESSAGES IDS`, RP-147).
    fn refused(&self, id: Id, code: u16, name: &str, why: Message) -> String {
        let why = if self.clients.get(&id).is_some_and(|c| c.ids) { Value::from(why).to_string() } else { why.to_string() };
        format!("{code} {name} ERROR {why}")
    }

    /// Run a command; no lines when it waits for Spotify.
    #[allow(clippy::too_many_arguments)]
    fn run(&mut self, id: Id, req: &Option<String>, name: &str, mut cmd: Command, now: u64, fx: &mut Fx, out: &mut Out) -> Vec<String> {
        // A press on a screen or a deck uses the armed transition; a script only when it asks (#419).
        if let Command::Play { clip: None, mix: None, transition: t @ None, .. } = &mut cmd {
            *t = (id != NOBODY).then_some(Uses::Armed);
        }
        let ok = |code: u16| format!("{code} {name} OK");
        // The headphones: what cannot be heard there is refused, with the reason, and never goes to the arena instead (#215).
        if let Some(why) = self.core.pfl_silent().filter(|_| cmd.listens() || cmd.pfl() && self.core.player().is_none()) {
            return vec![self.refused(id, 403, name, why)];
        }
        let spotify_on = self.spotify["state"] != "off";
        let job = |op| Job { client: id, req: req.clone(), name: name.to_string(), op };
        // A Spotify track not yet in the media index: its length comes from Spotify first.
        if let Some(clip) = new_spotify_clip(&cmd).filter(|c| spotify_on && !self.core.media.contains_key(*c)) {
            if spotify::parse_link(clip).is_some_and(|l| l.kind == spotify::Kind::Track && l.uri() == clip) {
                out.jobs.push(job(JobOp::Length { clip: clip.to_string(), then: cmd.clone() }));
                return Vec::new();
            }
        }
        match cmd {
            Command::Streaming(StreamingOp::Status) => vec![ok(201), self.streaming_json().to_string()],
            // Only Spotify is built (#39): another service is not available here.
            Command::Streaming(StreamingOp::Service(s, _)) if s != "SPOTIFY" => vec![format!("404 {name} ERROR")],
            // A link no service knows.
            Command::Streaming(StreamingOp::Link(l)) if spotify::parse_link(&l).is_none() => vec![format!("403 {name} ERROR")],
            Command::Streaming(StreamingOp::Service(_, ServiceOp::Status)) => vec![ok(201), self.spotify.to_string()],
            // What is known is known with the service off too.
            Command::Streaming(StreamingOp::Tracks) => reply_lines(
                name,
                Reply::List(
                    self.streaming_tracks()
                        .into_iter()
                        .map(|t| {
                            let mut v = track_json(&t.clip, t.title.as_deref(), t.artist.as_deref(), t.length, t.art.as_deref());
                            if t.added > 0 {
                                v["added"] = t.added.into();
                            }
                            if self.core.away(&t.clip, None) {
                                v["away"] = true.into();
                            }
                            v.to_string()
                        })
                        .collect(),
                ),
            ),
            // Spotify gives no sound to read ahead of time.
            Command::Waveform(clip, _) if streams(&clip) || !self.core.media.contains_key(&clip) => {
                vec![format!("404 {name} ERROR")]
            }
            Command::Waveform(clip, part) => {
                out.jobs.push(job(JobOp::Waveform(clip, part)));
                Vec::new()
            }
            // A streaming track's cover has an address (`art` in CINF); this is for the files.
            Command::Thumbnail(clip) if streams(&clip) || !self.core.media.contains_key(&clip) => {
                vec![format!("404 {name} ERROR")]
            }
            Command::Thumbnail(clip) => {
                out.jobs.push(job(JobOp::Thumbnail(clip)));
                Vec::new()
            }
            // Only a file has a Spotify track to find: 404 for no such file, 403 for one with no mark (a demo clip).
            Command::Streaming(StreamingOp::Find(clip) | StreamingOp::Match(clip, _)) if is_spotify(&clip) || self.core.file(&clip).is_none() => {
                vec![format!("404 {name} ERROR")]
            }
            Command::Streaming(StreamingOp::Match(clip, to)) => match self.match_file(&clip, to.as_deref(), fx) {
                Ok(()) => vec![ok(202)],
                Err(code) => vec![format!("{code} {name} ERROR")],
            },
            Command::Streaming(_) if !spotify_on => vec![format!("503 {name} FAILED")],
            Command::Streaming(StreamingOp::Service(_, ServiceOp::App(app))) if !spotify::is_client_id(&app) => {
                vec![self.refused(id, 403, name, msg!("refused.client_id"))]
            }
            // Only a box is lent out.
            Command::Streaming(StreamingOp::Service(_, ServiceOp::Keep(_))) if !self.on_a_box() => vec![format!("501 {name} FAILED")],
            // A login there belongs to a paired device; the box itself has nobody.
            Command::Streaming(StreamingOp::Service(_, ServiceOp::Login)) if self.on_a_box() && self.screen(id).is_none() => {
                vec![self.refused(id, 403, name, msg!("refused.spotify_unpaired"))]
            }
            Command::Streaming(op) => {
                let mine = self.screen(id);
                out.jobs.push(job(match op {
                    StreamingOp::Service(_, ServiceOp::Login) => JobOp::Login(self.device(id)),
                    StreamingOp::Service(_, ServiceOp::Code(u)) => JobOp::Code(u, mine),
                    StreamingOp::Service(_, ServiceOp::App(client)) => JobOp::App(client),
                    StreamingOp::Service(_, ServiceOp::Keep(on)) => match self.device(id) {
                        None => return vec![self.refused(id, 403, name, msg!("refused.spotify_device"))],
                        device => JobOp::Keep(device, on),
                    },
                    StreamingOp::Service(_, ServiceOp::Logout) => JobOp::Logout,
                    StreamingOp::Service(_, ServiceOp::Fetch) => JobOp::Module,
                    StreamingOp::Link(l) => JobOp::Link(l),
                    StreamingOp::Find(clip) => {
                        let i = self.core.file(&clip).expect("asked above");
                        let title = i.title.clone().unwrap_or_else(|| clip.rsplit('/').next().unwrap_or(&clip).to_string());
                        JobOp::Find(spotify::Wanted { title, artist: i.artist.clone().unwrap_or_default(), ms: i.length, isrc: i.isrc.clone() })
                    }
                    StreamingOp::Match(..) | StreamingOp::Status | StreamingOp::Tracks | StreamingOp::Service(_, ServiceOp::Status) => {
                        unreachable!("answered above")
                    }
                }));
                Vec::new()
            }
            Command::Update(_) if self.update.is_null() => vec![format!("501 {name} FAILED")],
            Command::Update(UpdateOp::Info) => {
                let mut v = self.update.clone();
                v["quiet"] = self.quiet(now).into();
                vec![format!("201 {name} OK"), v.to_string()]
            }
            Command::Update(op) if self.update["state"] != if op == UpdateOp::Install { "ready" } else { "waiting" } => {
                vec![format!("403 {name} ERROR")]
            }
            Command::Update(op) => {
                out.jobs.push(job(JobOp::Update(op)));
                Vec::new()
            }
            Command::Status => vec![ok(201), self.status(now).to_string()],
            Command::Check => vec![ok(201), crate::check::check(&self.core, &self.spotify, &self.game, &self.automation.json()).to_string()],
            Command::OutputLevel(op) => match (self.output_level, op) {
                (None, _) => vec![format!("501 {name} FAILED")],
                (Some(l), None) => vec![format!("201 {name} OK"), json!({"level": l.word()}).to_string()],
                (Some(_), Some(to)) => {
                    out.jobs.push(job(JobOp::OutputLevel(to)));
                    Vec::new()
                }
            },
            // Only a kit's network is the server's to change.
            Command::Network(_) if self.network.is_null() => vec![format!("501 {name} FAILED")],
            Command::Network(op) => {
                out.jobs.push(job(JobOp::Network(op)));
                Vec::new()
            }
            Command::Venue(op) => match self.venue_op(op, fx) {
                Ok(r) => reply_lines(name, r),
                Err(code) => vec![format!("{code} {name} {}", if code >= 500 { "FAILED" } else { "ERROR" })],
            },
            // Before every file is read, some would be missing from it.
            Command::MediaExport(_) if self.core.reading.is_some() => vec![format!("503 {name} FAILED")],
            Command::MediaExport(venue) => vec![ok(201), self.export(&venue, now).to_string()],
            Command::Hello { version, name: who, token } => {
                if version != crate::PROTOCOL {
                    return vec![format!("403 {name} ERROR")];
                }
                self.clients.get_mut(&id).expect("client").asks = true;
                let c = &self.clients[&id];
                let secure = self.secure_ports;
                let encrypted = c.secure;
                let password = c.desk.then(|| (self.pairing.has_password(), !self.pairing.users().is_empty()));
                let user = |who: &str| self.pairing.user_at(who, encrypted).map(str::to_string);
                let user = if token.is_some() || c.screen.as_ref() == Some(&who) { user(&who) } else { None };
                let left = self.pairing.is_by_way().then(|| token.is_some().then(|| self.pairing.left(&who, encrypted)).flatten());
                // the sound goes the same way as the commands
                let sound = self.sound_port.map(|p| secure.filter(|_| c.secure).map_or(p, |(_, web)| web));
                let hello = |role: Option<Role>| {
                    let mut v = json!({"server": crate::SERVER, "protocol": crate::PROTOCOL, "access": access(role)});
                    if let Some(r) = role {
                        v["role"] = r.as_str().into();
                    }
                    if role == Some(Role::Admin) {
                        v["admin"] = true.into();
                    }
                    if let Some(p) = sound {
                        v["sound"] = p.into();
                    }
                    if let Some((ovcp, web)) = secure {
                        v["secure"] = json!({"ovcp": ovcp, "web": web});
                    }
                    if let Some((has, users)) = password {
                        v["password"] = has.into();
                        v["users"] = users.into();
                    }
                    if let Some(u) = user.as_ref().filter(|_| role.is_some()) {
                        v["user"] = u.as_str().into();
                    }
                    if let Some(left) = left.filter(|_| role.is_some()) {
                        v["left"] = left.into();
                    }
                    vec![ok(201), v.to_string()]
                };
                match token.as_deref().map(|t| self.pairing.screen(t, c.secure).map(|s| (s.name.clone(), s.role))) {
                    // A paired screen: its token, under its own name.
                    Some(Some((paired, role))) if paired == who => {
                        let wall = self.wall(now);
                        self.pairing.seen(&paired, encrypted, wall);
                        self.save_screens(out);
                        let c = self.clients.get_mut(&id).expect("client");
                        c.screen = Some(paired);
                        c.key = token.as_deref().map(pair::login_key);
                        if !c.trusted {
                            c.role = Some(role);
                        }
                    }
                    // On the server's own machine a token is not needed.
                    _ if c.trusted => {}
                    // A token not known (forgotten with UNPAIR), or another screen's: pair again.
                    Some(_) => {
                        if self.refused.write(now) {
                            eprintln!("#{id} {who:?} is not let in: its token is not known here, and it has to pair again");
                        }
                        return vec![format!("503 {name} FAILED")];
                    }
                    // Not paired: it may pair, but not take a name (nor a screen's place, nor its replies).
                    None if c.role.is_none() => return hello(None),
                    // Paired on this connection, it has the name that it paired with and no other (#855).
                    None if c.screen.as_ref() != Some(&who) => return vec![format!("503 {name} FAILED")],
                    None => {}
                }
                // The same screen again: the older connection is closed, its remembered replies carry over.
                // One on the server's own machine and a paired one of the same name are two.
                let own = self.clients[&id].trusted;
                let older = |i: &Id, c: &Client| *i != id && c.trusted == own && c.name.as_deref() == Some(&who);
                let older: Vec<Id> = self.clients.iter().filter(|(i, c)| older(i, c)).map(|(i, _)| *i).collect();
                for o in older {
                    self.clients.remove(&o);
                    out.close.push((o, "the same device has come again on another connection"));
                }
                let mine = self.replies.remove(&format!("#{id}")).unwrap_or_default();
                self.replies.entry(key_of(&who, own)).or_default().extend(mine);
                for w in self.waiting.iter_mut().filter(|w| w.key == format!("#{id}")) {
                    w.key = key_of(&who, own);
                }
                let c = self.clients.get_mut(&id).expect("client");
                c.name = Some(who);
                let reply = hello(c.role);
                self.open_login(out);
                reply
            }
            Command::PairPin(role) => {
                let by = self.clients.get(&id).and_then(|c| c.screen.clone());
                let (pin, left) = match role {
                    None => self.pairing.pin(now),
                    Some(r) => self.pairing.pin_as(r, by.as_deref(), now),
                };
                // None: closed after wrong PINs, and when the next one comes.
                vec![ok(201), json!({"pin": pin, "seconds": left.div_ceil(1000), "role": role.unwrap_or(self.pairing.first())}).to_string()]
            }
            Command::PairLink(_) if self.network.is_null() => vec![format!("501 {name} FAILED")],
            Command::PairLink(role) => {
                let by = self.clients.get(&id).and_then(|c| c.screen.clone());
                let code = self.pairing.link(by.as_deref(), role, now);
                // Phones come by Wi-Fi: the box's own, in plain text, or the venue's, where everything is encrypted (#664). In capitals the
                // picture is smaller, and an address means the same.
                // On the venue's by its address there, as phones are slow to find the name (#835).
                let venue = self.network["wifi"] == "venue";
                let how = if venue && self.secure_ports.is_some() { "HTTPS" } else { "HTTP" };
                let address =
                    self.network["address"].as_str().filter(|a| venue && a.split('.').count() == 4 && a.split('.').all(|n| n.parse::<u8>().is_ok()));
                let url = format!("{how}://{}/P/{code}", address.unwrap_or("OVDJ.LOCAL"));
                let qr = crate::qr::link(&url);
                let role = role.unwrap_or(self.pairing.first());
                let v = json!({"code": code, "url": url, "seconds": pair::PIN_MS / 1000, "readonly": role == Role::Viewer, "role": role, "qr": qr});
                vec![ok(201), v.to_string()]
            }
            Command::Pair(PairWith { pin: code, name: screen, .. }) if line::is_code(&code) => {
                let (wall, secure) = (self.wall(now), self.clients.get(&id).is_some_and(|c| c.secure));
                let Ok(p) = self.pairing.pair_by_link(&code, &screen, secure, now, wall) else {
                    if self.refused.write(now) {
                        eprintln!("pairing refused: a link that is used, too old or none, or a wrong name");
                    }
                    return vec![format!("403 {name} ERROR")];
                };
                let from = p.by.as_ref().map_or("the box's display".into(), |b| format!("{b:?}"));
                eprintln!("paired the device {:?} as {} by a link from {from}", p.name, p.role.as_str());
                vec![ok(201), self.paired_as(id, &p, fx, out)]
            }
            Command::Pair(PairWith { pin, name: screen, readonly }) => {
                let c = &self.clients[&id];
                let (wall, secure, from) = (self.wall(now), c.secure, c.from.clone());
                match self.pairing.pair(&pin, &screen, readonly, &from, secure, now, wall) {
                    Ok(p) => {
                        eprintln!("paired the device {:?} as {}", p.name, p.role.as_str());
                        vec![ok(201), self.paired_as(id, &p, fx, out)]
                    }
                    Err(e) => {
                        if self.refused.write(now) {
                            eprintln!("pairing refused: {}", if e.code() == 503 { "closed after wrong PINs" } else { "a wrong PIN or name" });
                        }
                        // It has just closed: whoever is in hears that somebody guesses (#668).
                        match e {
                            PairError::Shuts(Shut::All(ms)) => self.warn_into(msg!("pairing.closed", minutes = ms.div_ceil(60_000)), out),
                            PairError::Shuts(Shut::One(ms)) => self.warn_into(msg!("pairing.closed_to_one", minutes = ms.div_ceil(60_000)), out),
                            PairError::Wrong | PairError::Closed => {}
                        }
                        vec![format!("{} {name} {}", e.code(), if e.code() >= 500 { "FAILED" } else { "ERROR" })]
                    }
                }
            }
            Command::PairPassword(..) if !self.clients.get(&id).is_some_and(|c| c.desk) => vec![format!("501 {name} FAILED")],
            Command::PairPassword(password, screen, Some(user)) if user.to_lowercase() == pair::FIRST.to_lowercase() => {
                self.run(id, req, name, Command::PairPassword(password, screen, None), now, fx, out)
            }
            Command::PairPassword(password, screen, user) => {
                match self.pairing.try_password(user.as_deref(), &screen, &self.clients[&id].from, now) {
                    Ok(against) => {
                        out.jobs.push(job(JobOp::Password(Tried { password, against, name: screen, user })));
                        Vec::new()
                    }
                    Err(e) => {
                        if self.refused.write(now) {
                            let why = if e.code() == 403 { "a wrong name" } else { "the password is closed after wrong ones, or there is none" };
                            eprintln!("pairing refused: {why}");
                        }
                        vec![format!("{} {name} {}", e.code(), if e.code() >= 500 { "FAILED" } else { "ERROR" })]
                    }
                }
            }
            // Only a box lets devices in for a time, and has a password.
            Command::Keep(..) | Command::Password(_) | Command::User(_) if !self.pairing.is_by_way() => vec![format!("501 {name} FAILED")],
            Command::Password(PasswordOp::Info) => vec![ok(201), json!({"set": self.pairing.has_password()}).to_string()],
            Command::Keep(screen, false) if self.pairing.screens().iter().any(|s| s.name == screen && s.user.is_some()) => {
                vec![self.refused(id, 403, name, msg!("refused.user_is_kept"))]
            }
            Command::Keep(screen, on) => match self.pairing.keep(&screen, on) {
                Ok(()) => {
                    eprintln!("the device {screen:?} is {}, by {}", if on { "kept" } else { "let in for 6 hours" }, self.who(id));
                    self.save_screens(out);
                    fx.ev("KEEP", json!({"name": screen, "left": (!on).then_some(self.pairing.lease())}));
                    vec![ok(202)]
                }
                Err(403) => vec![self.refused(id, 403, name, msg!("refused.admin_is_kept"))],
                Err(code) => vec![format!("{code} {name} ERROR")],
            },
            Command::Password(PasswordOp::Clear) => {
                eprintln!("the engine has no password any more, by {}", self.who(id));
                let gone = self.pairing.set_password(None, self.its(id).as_ref());
                self.logged_out(gone, "password", fx, out);
                fx.ev("PASSWORD", json!({"set": false}));
                vec![ok(202)]
            }
            Command::Password(PasswordOp::Set(_)) | Command::User(UserOp::Add(..) | UserOp::Password(..))
                if !self.clients.get(&id).is_some_and(|c| c.secure || c.trusted) =>
            {
                vec![self.refused(id, 403, name, msg!("refused.password_in_plain"))]
            }
            Command::Password(PasswordOp::Set(p)) | Command::User(UserOp::Add(_, _, p) | UserOp::Password(_, p, _))
                if !(8..=128).contains(&p.0.chars().count()) || p.0.chars().any(char::is_control) =>
            {
                vec![self.refused(id, 403, name, msg!("refused.password_length"))]
            }
            Command::Password(PasswordOp::Set(p)) => {
                out.jobs.push(job(JobOp::NewPassword(NewPassword { new: p, old: None, whose: Whose::Engine, from: String::new() })));
                Vec::new()
            }
            Command::User(op) => match self.user_op(id, name, op, now, fx, out) {
                Ok(op) => {
                    out.jobs.push(job(JobOp::NewPassword(op)));
                    Vec::new()
                }
                Err(reply) => reply,
            },
            Command::Paired => {
                let connected: HashSet<&str> = self.clients.values().filter_map(|c| c.screen.as_deref()).collect();
                reply_lines(
                    name,
                    Reply::List(
                        self.pairing
                            .listed()
                            .iter()
                            .map(|s| {
                                let mut v = json!({"name": s.name, "readonly": s.role == Role::Viewer, "role": s.role, "paired": s.paired, "last_seen": s.last_seen, "connected": connected.contains(s.name.as_str())});
                                if let Some(u) = &s.user {
                                    v["user"] = u.as_str().into();
                                }
                                if s.role == Role::Admin {
                                    v["admin"] = true.into();
                                }
                                if let Some(by) = &s.by {
                                    v["by"] = by.as_str().into();
                                }
                                if self.pairing.is_by_way() {
                                    v["left"] = s.left.into();
                                    v["way"] = json!(s.way);
                                    if let Some(ms) = self.pairing.away(&s.name, now).filter(|_| v["connected"] == false) {
                                        v["away"] = (ms / 1000).into();
                                    }
                                }
                                v.to_string()
                            })
                            .collect(),
                    ),
                )
            }
            Command::Admin(screen, on) => {
                let is = self.pairing.screens().iter().filter(|s| s.name == screen).map(|s| s.role).max();
                match (is, on) {
                    (None, _) => vec![format!("404 {name} ERROR")],
                    // it is none already
                    (Some(r), false) if r < Role::Admin => vec![ok(202)],
                    _ => self.set_role(id, name, &screen, if on { Role::Admin } else { Role::Dj }, fx, out),
                }
            }
            Command::Role(screen, role) => self.set_role(id, name, &screen, role, fx, out),
            Command::PlayLog(PlayLogOp::Status) => vec![ok(201), self.plays.json().to_string()],
            Command::PlayLog(op) => {
                out.jobs.push(job(JobOp::PlayLog(op, self.plays.file())));
                Vec::new()
            }
            // The engine's own machine may: it is an Admin itself.
            Command::Unpair(screen) if self.pairing.last_admin(&screen) && !self.clients[&id].trusted => {
                vec![self.refused(id, 403, name, msg!("refused.last_admin"))]
            }
            Command::Unpair(screen) => {
                let who = self.who(id);
                if !self.pairing.unpair(&screen) {
                    return vec![format!("404 {name} ERROR")];
                }
                eprintln!("forgot the device {screen:?}, by {who}");
                self.save_screens(out);
                self.forget_login(&screen, out);
                // Its connections end; from another computer it must pair again.
                for (i, c) in &self.clients {
                    if c.screen.as_deref() == Some(&screen) && !c.trusted {
                        out.close.push((*i, "its device was forgotten"));
                    }
                }
                for c in self.clients.values_mut() {
                    if c.screen.as_deref() == Some(&screen) {
                        (c.screen, c.key) = (None, None);
                        // Nothing more from it, even what it sends before the connection is gone: a PIN would be spent, and the answer lost.
                        if !c.trusted {
                            (c.role, c.over) = (None, true);
                        }
                    }
                }
                self.replies.remove(&key_of(&screen, false));
                fx.events.push(unpaired(&screen, "forgotten"));
                vec![ok(202)]
            }
            Command::Subscribe(topics) => {
                let c = self.clients.get_mut(&id).expect("client");
                c.topics.extend(topics);
                let seq = c.seq;
                let mut state = Map::new();
                state.insert("seq".into(), seq.into());
                state.insert("rev".into(), self.rev.into());
                state.extend(self.full_state(now));
                vec![ok(201), Value::Object(state).to_string()]
            }
            Command::Info(None) => vec![ok(201), Value::Object(self.full_state(now)).to_string()],
            Command::GameType(op) => match self.gametype_op(op, id, now, fx, out) {
                Ok(json) => vec![ok(201), json.to_string()],
                Err(r) => vec![self.refused(id, r.code, name, r.why)],
            },
            Command::Automation(op) => match self.automation_op(op, out) {
                Ok(reply) => reply_lines(name, reply),
                Err((500, why)) => vec![format!("500 {name} FAILED {why}")],
                Err((code, why)) => vec![self.refused(id, code, name, why)],
            },
            Command::Session(op) => match self.session_op(op, now, fx, out) {
                Ok(reply) => reply_lines(name, reply),
                Err(500) => vec![format!("500 {name} FAILED")],
                Err(code) => vec![format!("{code} {name} ERROR")],
            },
            Command::Match(op) => match self.game.apply(&op) {
                Ok((reply, events)) => {
                    fx.events = events;
                    reply_lines(name, reply)
                }
                // 5xx: the server could not (not built, the site not read).
                Err(code) if code >= 500 => vec![format!("{code} {name} FAILED")],
                Err(code) => vec![format!("{code} {name} ERROR")],
            },
            Command::Unsubscribe(from) => {
                let topics = &mut self.clients.get_mut(&id).expect("client").topics;
                topics.retain(|t| !from.is_empty() && !from.contains(t));
                vec![ok(202)]
            }
            Command::Ping(tok) => vec![
                ok(201),
                match tok {
                    Some(t) => format!("PONG {}", line::quote(&t)),
                    None => "PONG".into(),
                },
            ],
            Command::Messages(ids) => {
                self.clients.get_mut(&id).expect("client").ids = ids;
                vec![ok(202)]
            }
            Command::Version => vec![ok(201), crate::SERVER.into()],
            Command::Bye => {
                out.close.push((id, "it said BYE"));
                vec![ok(202)]
            }
            Command::NotBuilt => vec![format!("501 {name} FAILED")],
            cmd => match self.core.apply(&cmd, now) {
                Ok((reply, f)) => {
                    *fx = f;
                    if matches!(cmd, Command::Transition(Some(_))) && fx.events.iter().any(|e| e.name == "TRANSITION") {
                        self.happen("transition_armed", ports::in_seconds(self.core.transition.json()));
                    }
                    if let Command::Lane(LaneOp::Remove(a)) = &cmd {
                        self.happened.push_back((REMOVED, a.to_string().into(), Led::new()));
                    }
                    if let Command::Lane(LaneOp::Add { addr, look, .. } | LaneOp::Set { addr, look, .. }) = &cmd {
                        if look.then.is_some() {
                            self.thens(Some(*addr));
                        }
                    }
                    if let Command::Play { addr, clip: None, .. } = &cmd {
                        if id != NOBODY {
                            self.happen("pressed", json!({"lane": addr.to_string()}));
                        }
                    }
                    if let Command::Lane(LaneOp::Move(from, to)) = &cmd {
                        if from != to {
                            // the whole state says all of the lane there; nothing of it before that, no screen knows it yet
                            let there = Some(Value::from(to.to_string()));
                            fx.events.retain(|e| e.body.get("layer") != there.as_ref());
                            let (from, to) = (*from, *to);
                            self.with_automation(out, |a, h, now, at| a.lane_moved(from, to, h, now, at));
                            self.whole(now, fx);
                        }
                    }
                    reply_lines(name, reply)
                }
                Err(code) => {
                    // A lane on a channel the venue lacks: the reason, for the one setting it up.
                    vec![match &cmd {
                        Command::Lane(LaneOp::Add { addr, .. }) if code == 401 && !self.core.channels.contains_key(&addr.channel) => {
                            self.refused(id, code, name, msg!("channel.missing", channel = addr.channel))
                        }
                        _ => format!("{code} {name} ERROR"),
                    }]
                }
            },
        }
    }

    fn session_op(&mut self, op: SessionOp, now: u64, fx: &mut Fx, out: &mut Out) -> Result<Reply, u16> {
        match op {
            SessionOp::Info => Ok(Reply::One(self.session_json().to_string())),
            // With the teams shown when it was saved (else those set by hand) and how many songs and lanes it holds (#77).
            SessionOp::List => Ok(Reply::List(
                self.store
                    .list()
                    .into_iter()
                    .map(|f| {
                        let m = &f.show.match_;
                        let (home, away) = f.teams.clone().unwrap_or((m.home.clone(), m.away.clone()));
                        let team = |t: Option<state::SavedTeam>| t.map_or(Value::Null, |t| json!({"name": t.name, "code": t.code}));
                        let lanes = f.show.lanes.values().flat_map(|l| l.values());
                        let songs: usize = lanes.clone().map(|l| l.cued.iter().count() + l.waiting.len() + l.played.len()).sum();
                        json!({
                            "name": f.name, "saved": f.saved, "game": m.game, "score": {"home": m.score.0, "away": m.score.1},
                            "home": team(home), "away": team(away), "songs": songs, "lanes": lanes.count(),
                        })
                        .to_string()
                    })
                    .collect(),
            )),
            SessionOp::Save { name, overwrite } => {
                let name = match name {
                    Some(n) => state::check_name(&n).ok_or(403u16)?,
                    None => self.session.clone().ok_or(402u16)?,
                };
                if !overwrite && self.store.exists(&name) {
                    return Err(403);
                }
                let show = self.show();
                let base = self.print();
                let shown = |side: &str| serde_json::from_value::<state::SavedTeam>(self.game.json()[side].clone()).ok();
                let teams = Some((shown("home"), shown("away")));
                if let Err(e) = self.store.write(SessionFile { version: state::VERSION, name: name.clone(), saved: 0, show, teams }) {
                    self.warn_into(msg!("save.failed", why = e), out);
                    return Err(500);
                }
                self.session = Some(name);
                self.base = base;
                Ok(Reply::Ok)
            }
            SessionOp::Load { name, fresh } => {
                if self.playing() {
                    return Err(403);
                }
                if state::check_name(&name).is_none() {
                    return Err(404);
                }
                let mut file = match self.store.read(&name) {
                    ovdj_store::Loaded::Ok(f) => f,
                    ovdj_store::Loaded::Missing => return Err(404),
                    ovdj_store::Loaded::Recovered(f, why) => {
                        self.warn_into(msg!("state.recovered", why = why), out);
                        f
                    }
                    ovdj_store::Loaded::Broken(why) => {
                        self.warn_into(msg!("session.unreadable", why = why), out);
                        return Err(500);
                    }
                };
                file.show.follow(&self.core); // which is no change to save
                let base = state::fingerprint(&file.show);
                if fresh {
                    // A new game with this session's music: Played cleared, the match from 0–0.
                    for lanes in file.show.lanes.values_mut() {
                        for l in lanes.values_mut() {
                            l.played.clear();
                        }
                    }
                    // The teams stay: a new game, mostly the same teams (#77).
                    let m = &file.show.match_;
                    file.show.match_ = m.next();
                }
                self.replace(&file.show, now, fx, out);
                self.session = Some(file.name);
                self.base = base;
                Ok(Reply::Ok)
            }
            // A new game with the pads as they are (#98): the session stays the same one.
            SessionOp::Restart => {
                if self.playing() {
                    return Err(403);
                }
                self.core.end_held(fx);
                let mut show = self.show();
                for l in show.lanes.values_mut().flat_map(|l| l.values_mut()) {
                    *l = state::restart(l);
                }
                show.match_ = show.match_.next();
                self.replace(&show, now, fx, out);
                Ok(Reply::Ok)
            }
            SessionOp::New => {
                if self.playing() {
                    return Err(403);
                }
                self.core.end_held(fx);
                // The lanes stay as they are; what is in them goes, and the match starts from 0–0.
                let mut show = self.show();
                for lanes in show.lanes.values_mut() {
                    for l in lanes.values_mut() {
                        *l = state::SavedLane {
                            cued: None,
                            waiting: Vec::new(),
                            played: Vec::new(),
                            starts: Default::default(),
                            ends: Default::default(),
                            ..l.clone()
                        };
                    }
                }
                // The match from 0–0; the teams set by hand stay (#77).
                show.match_ = show.match_.next();
                self.replace(&show, now, fx, out);
                self.session = None;
                self.base = self.print();
                Ok(Reply::Ok)
            }
            // Not while a song plays, as its half would be in the log.
            SessionOp::Private(on) => {
                if self.playing() {
                    return Err(403);
                }
                self.plays.set_private(on, now, &(self.clock)(now));
                Ok(Reply::Ok)
            }
            SessionOp::Delete(name) => {
                // No session has a name that cannot be one; as a file's it could be too long (#369).
                if state::check_name(&name).is_none() {
                    return Err(404);
                }
                match self.store.delete(&name) {
                    Ok(true) => {}
                    Ok(false) => return Err(404),
                    Err(e) => {
                        self.warn_into(msg!("save.failed", why = e), out);
                        return Err(500);
                    }
                }
                if self.session.as_deref().is_some_and(|s| state::slug(s) == state::slug(&name)) {
                    // What was this session is not saved anywhere now.
                    self.session = None;
                    self.base = String::new();
                }
                Ok(Reply::Ok)
            }
        }
    }

    /// `GAMETYPE`: a game type checked, loaded (every screen gets the whole state again, as after SESSION LOAD), or
    /// the lanes as one.
    fn gametype_op(&mut self, op: GameTypeOp, id: Id, now: u64, fx: &mut Fx, out: &mut Out) -> Result<Value, gametype::Refused> {
        let spotify_on = self.spotify["state"] != "off";
        let bad = |why: Message| gametype::Refused { code: 403, why };
        match op {
            GameTypeOp::Get(name) => {
                let name = name.or_else(|| self.session.clone()).unwrap_or_default();
                let game = Some(&self.game.format).filter(|f| **f != Format::default()).cloned();
                let gt = gametype::GameType { automation: self.automation.saved(), game, ..gametype::from_core(&self.core, &name) };
                Ok(gametype::to_json(&gt))
            }
            GameTypeOp::Sport(sport) => {
                let said = json!({"sport": sport});
                if self.core.sport != sport {
                    self.core.sport = sport;
                    self.gametype_event(fx);
                }
                Ok(said)
            }
            GameTypeOp::Show(what, on) => {
                let was = self.core.show;
                match what {
                    ShowWhat::Score => self.core.show.score = on,
                    ShowWhat::Clock => self.core.show.clock = on,
                }
                if self.core.show != was {
                    self.gametype_event(fx);
                }
                Ok(json!({"show": self.core.show}))
            }
            GameTypeOp::Check(json) => gametype::check(&self.core, &gametype::parse(&json).map_err(bad)?.follow(&self.core), spotify_on),
            GameTypeOp::Load(json) => {
                let gt = gametype::parse(&json).map_err(bad)?.follow(&self.core);
                let before = self.core.sport.clone();
                let first = self.core.channels.values().all(|c| c.lanes.is_empty());
                let loaded = gametype::load(&mut self.core, &gt, spotify_on)?;
                // Of another sport, without a format of its own: not that of the sport before. Nor is one left behind by what is no game.
                let no_game = !gt.show.score && !gt.show.clock;
                let other = no_game || before.is_some() && gt.sport.is_some() && before != gt.sport;
                let format = gt.game.clone().or_else(|| other.then(Format::default)).unwrap_or_else(|| self.game.format.clone());
                if first {
                    // the lanes of an engine that had none: no game was played with others, and one may have been chosen (`--game`)
                    if format != self.game.format {
                        fx.events.extend(self.game.play_as(format));
                    }
                } else {
                    // a new game, as `SESSION RESTART` has it (#682); a session that writes no plays goes on so
                    self.health.new_game();
                    if !self.plays.private() {
                        self.plays.new_game(now, &(self.clock)(now));
                    }
                    let new = state::SavedMatch { format: Some(format).filter(|f| *f != Format::default()), ..self.show().match_.next() };
                    fx.events.extend(state::apply_match(&mut self.game, &new));
                    self.manual = new;
                }
                fx.audio.extend(loaded.audio);
                if !loaded.marked.is_empty() {
                    let Value::Object(body) = json!({"added": loaded.marked, "removed": [], "renamed": []}) else { unreachable!() };
                    fx.events.push(Event { name: "MEDIA", topic: Topic::State, body });
                }
                for clip in loaded.learn {
                    out.jobs.push(Job { client: id, req: None, name: "GAMETYPE".into(), op: JobOp::Learn(clip) });
                }
                self.with_automation(out, |a, h, now, at| a.replace(&gt.automation, h, now, at));
                self.thens(None);
                self.whole(now, fx);
                fx.events.push(self.game.info_event());
                let mut said = json!({"name": gt.name, "lanes": gt.lanes.len(), "missing": loaded.missing});
                said.as_object_mut().expect("an object").extend(loaded.plan);
                Ok(said)
            }
        }
    }

    /// The sport and what a game page shows were chosen.
    fn gametype_event(&self, fx: &mut Fx) {
        let Value::Object(body) = json!({"sport": self.core.sport, "show": self.core.show}) else { unreachable!() };
        fx.events.push(Event { name: "GAMETYPE", topic: Topic::State, body });
    }

    /// Whether any lane is in use (see [`Core::playing`]).
    fn playing(&self) -> bool {
        !self.core.playing().is_empty()
    }

    /// Every screen gets the whole state again.
    fn whole(&mut self, now: u64, fx: &mut Fx) {
        // the automation is told after it
        if self.told_automation != json!([]) {
            self.told_automation = Value::Null;
        }
        let mut st = match self.core.info(None, now) {
            Ok(Value::Object(m)) => m,
            _ => Map::new(),
        };
        self.game.state(&mut st);
        fx.events.push(Event { name: "STATE", topic: Topic::State, body: st });
    }

    /// Put a show in place of the one running (nothing plays): the screens get the whole state again as `STATE`,
    /// and `MATCHINFO`.
    fn replace(&mut self, show: &state::Show, now: u64, fx: &mut Fx, out: &mut Out) {
        self.core.end_held(fx);
        self.health.new_game();
        self.plays.new_game(now, &(self.clock)(now)); // and it is live (#232)
        fx.audio.extend(state::apply_show(&mut self.core, show));
        fx.events.extend(state::apply_match(&mut self.game, &show.match_));
        self.manual = show.match_.clone();
        self.with_automation(out, |a, h, now, at| a.replace(&show.automation, h, now, at));
        self.thens(None);
        self.whole(now, fx);
        fx.events.push(self.game.info_event());
    }

    /// A page read from OVR for `game`: its changes go to the screens subscribed to MATCH.
    pub fn feed_page(&mut self, site: Source, game: &str, page: feed::Page) -> Out {
        if self.game.blank(site, game, &page) {
            return self.feed_failed(site, game);
        }
        self.health.answered(self.at);
        let late = self.game.catching_up();
        let events = self.game.page(site, game, page);
        if late {
            self.see_game(true);
        }
        self.events(events)
    }

    /// A fetch from OVR failed.
    pub fn feed_failed(&mut self, site: Source, game: &str) -> Out {
        let was = self.game.under_way();
        let events = self.game.failed(site, game);
        let gone = was && !events.is_empty();
        let mut out = self.events(events);
        if gone {
            out.notices.push(msg!("notice.ovr", site = self.game.source.title()));
        }
        out
    }

    /// The scoreboard's input (#533) says that the game clock runs or stands; None: it cannot be read.
    pub fn scoreboard(&mut self, running: Option<bool>, now: u64) -> Out {
        let mut out = self.tick(now);
        let events = self.game.scoreboard(running);
        self.send(Fx { events, ..Fx::default() }, &mut out);
        out
    }

    pub fn feed_roster(&mut self, site: Source, game: &str, roster: feed::Roster) {
        self.game.roster(site, game, roster);
    }

    /// The game to follow on OVR now, for the edge that reads it.
    pub fn follows(&self) -> Follows {
        let g = &self.game;
        Follows { source: g.source, game: g.game.clone().filter(|_| g.polling()), switches: g.switches, lineup: g.lineup_wanted(), begun: g.begun }
    }

    /// The day's list of games is asked for, `today` being the day here: the site whose list is to be read; None when it was
    /// read a moment ago.
    pub fn games_wanted(&mut self, date: &str, today: &str, now: u64) -> Option<Source> {
        self.game.today = Some(today.to_string());
        (!self.game.games_fresh(date, now)).then_some(self.game.source)
    }

    /// The day's list was read ([`Game::listed`]). No screen is told: the one that asked gets it as its answer.
    pub fn games(&mut self, site: Source, date: &str, games: &[feed::Listed], today: &str, time: &str, now: u64) {
        self.game.listed(site, date, games, today, time, now);
    }

    /// The lanes in use now ([`Core::playing`]).
    pub fn lanes_in_use(&self) -> Vec<Addr> {
        self.core.playing()
    }

    /// This connection is this screen's from now on.
    fn let_in_as(&mut self, id: Id, screen: &str, token: &str, role: Role) {
        let c = self.clients.get_mut(&id).expect("client");
        c.screen = Some(screen.into());
        c.key = Some(pair::login_key(token));
        if !c.trusted {
            c.role = Some(role);
            if role < Role::Dj {
                c.topics.remove(&Topic::Health); // it may have been a DJ's until now
            }
        }
    }

    /// Who this is, for the log: the user and the device.
    fn who(&self, id: Id) -> String {
        match self.clients.get(&id) {
            Some(Client { screen: Some(s), secure, .. }) => match self.pairing.user_at(s, *secure) {
                Some(u) => format!("{u:?} on {s:?}"),
                None => format!("{s:?}"),
            },
            Some(c) if c.trusted => "the engine's own computer".into(),
            _ => "one that is not paired".into(),
        }
    }

    /// The screen that this connection is, as the pairing knows it.
    fn its(&self, id: Id) -> Option<pair::Out> {
        let c = self.clients.get(&id)?;
        Some((c.screen.clone()?, self.pairing.is_by_way().then_some(c.secure)))
    }

    /// `USER …` (#925). A password takes a while: what is to be done with it is given back, and everything else is its reply.
    fn user_op(&mut self, id: Id, name: &str, op: UserOp, now: u64, fx: &mut Fx, out: &mut Out) -> Result<NewPassword, Vec<String>> {
        let refused = |h: &Hub, why: Message| Err(vec![h.refused(id, 403, name, why)]);
        let none = || Err(vec![format!("404 {name} ERROR")]);
        let trusted = self.clients[&id].trusted;
        let last = |h: &Hub, user: &str| !trusted && h.pairing.last_admin_is_user(user);
        match op {
            UserOp::List => {
                let here: HashSet<(&str, bool)> = self.clients.values().filter_map(|c| Some((c.screen.as_deref()?, c.secure))).collect();
                let list = self.pairing.users().iter().map(|u| {
                    let its = || self.pairing.screens().iter().filter(|s| s.user.as_ref() == Some(&u.name));
                    let connected = its().any(|s| here.contains(&(s.name.as_str(), s.secure == Some(true))));
                    let devices: Vec<&str> = its().map(|s| s.name.as_str()).collect();
                    json!({"name": u.name, "role": u.role, "devices": devices, "connected": connected, "last_seen": u.last_seen}).to_string()
                });
                Err(reply_lines(name, Reply::List(list.collect())))
            }
            UserOp::Add(user, role, new) => {
                if !pair::user_name_ok(&user) {
                    return refused(self, msg!("refused.user_name"));
                }
                if self.pairing.is_taken(&user) {
                    return refused(self, msg!("refused.user_taken"));
                }
                Ok(NewPassword { new, old: None, whose: Whose::New(user, role), from: String::new() })
            }
            UserOp::Password(user, new, old) => {
                // before whether there is such a user: that is not for everybody to know
                let own = self.its(id).and_then(|(s, secure)| self.pairing.user_at(&s, secure == Some(true)).map(str::to_lowercase));
                let own = own == Some(user.to_lowercase());
                if !own && self.clients[&id].role != Some(Role::Admin) {
                    return refused(self, needs_role(Role::Admin));
                }
                let Some(user) = self.pairing.user(&user).map(|u| u.name.clone()) else { return none() };
                let old = match old.filter(|_| own) {
                    Some(old) => match self.pairing.try_old(&user, &self.clients[&id].from, now) {
                        Ok(against) => Some((old, against)),
                        Err(e) => return Err(vec![format!("{} {name} {}", e.code(), if e.code() >= 500 { "FAILED" } else { "ERROR" })]),
                    },
                    None if own => return refused(self, msg!("refused.old_password")),
                    None => None,
                };
                Ok(NewPassword { new, old, whose: Whose::User(user), from: self.clients[&id].from.clone() })
            }
            UserOp::Role(user, role) => {
                let Some(user) = self.pairing.user(&user).map(|u| u.name.clone()) else { return none() };
                if role < Role::Admin && last(self, &user) {
                    return refused(self, msg!("refused.last_admin"));
                }
                eprintln!("the user {user:?} is {} now, by {}", role.as_str(), self.who(id));
                let was = self.pairing.user(&user).map(|u| u.role);
                for (screen, secure) in self.pairing.set_users_role(&user, role) {
                    self.is_now(&screen, secure, was, role, fx);
                }
                self.save_screens(out);
                fx.ev("USER", json!({}));
                Err(vec![format!("202 {name} OK")])
            }
            UserOp::Logout(user) | UserOp::Remove(user) if last(self, &user) => refused(self, msg!("refused.last_admin")),
            UserOp::Logout(user) => {
                let Some(user) = self.pairing.user(&user).map(|u| u.name.clone()) else { return none() };
                eprintln!("the user {user:?} is logged out everywhere, by {}", self.who(id));
                let gone = self.pairing.log_out_user(&user, None);
                self.logged_out(gone, "user", fx, out);
                fx.ev("USER", json!({}));
                Err(vec![format!("202 {name} OK")])
            }
            UserOp::Remove(user) => {
                let Some(user) = self.pairing.user(&user).map(|u| u.name.clone()) else { return none() };
                eprintln!("the user {user:?} is removed, by {}", self.who(id));
                let gone = self.pairing.remove_user(&user);
                self.logged_out(gone, "user", fx, out);
                fx.ev("USER", json!({}));
                Err(vec![format!("202 {name} OK")])
            }
        }
    }

    /// Another password is ready to be kept.
    fn new_password(&mut self, id: Id, name: &str, n: NewPassword, h: pair::Hashed, fx: &mut Fx, out: &mut Out) -> Vec<String> {
        // meanwhile whoever asked may have been forgotten, or be less
        let role = self.clients.get(&id).filter(|c| !c.over).and_then(|c| c.role);
        let may = if n.old.is_some() { role.is_some() } else { role == Some(Role::Admin) };
        if !may {
            return vec![format!("403 {name} ERROR")];
        }
        let (who, its) = (self.who(id), self.its(id));
        match n.whose {
            Whose::Engine => {
                eprintln!("the engine has a new password, by {who}");
                let gone = self.pairing.set_password(Some(h), its.as_ref());
                self.logged_out(gone, "password", fx, out);
                fx.ev("PASSWORD", json!({"set": true}));
            }
            Whose::New(user, role) => {
                if self.pairing.add_user(&user, role, h).is_err() {
                    return vec![self.refused(id, 403, name, msg!("refused.user_taken"))];
                }
                eprintln!("there is a new user {user:?}, {}, by {who}", role.as_str());
                self.save_screens(out);
                fx.ev("USER", json!({}));
            }
            Whose::User(user) => {
                if let Some((_, against)) = &n.old {
                    self.pairing.knew_old(&n.from);
                    // another has changed it meanwhile
                    if !self.pairing.is_password_of(&user, against) {
                        return vec![self.refused(id, 403, name, msg!("refused.password"))];
                    }
                }
                let Some(gone) = self.pairing.set_users_password(&user, h, its.as_ref()) else { return vec![format!("404 {name} ERROR")] };
                eprintln!("the user {user:?} has a new password, by {who}");
                self.logged_out(gone, "password", fx, out);
                fx.ev("USER", json!({}));
            }
        }
        vec![format!("202 {name} OK")]
    }

    /// These are forgotten: their connections end, and they have to log in again.
    fn logged_out(&mut self, gone: Vec<pair::Out>, why: &str, fx: &mut Fx, out: &mut Out) {
        self.save_screens(out);
        let closes = if why == "user" { "its user was logged out" } else { "there is another password, or none" };
        for (screen, secure) in gone {
            eprintln!("logged out the device {screen:?}");
            for (i, c) in self.clients.iter_mut().filter(|(_, c)| c.screen.as_ref() == Some(&screen) && secure.is_none_or(|s| s == c.secure)) {
                (c.screen, c.key) = (None, None);
                if !c.trusted {
                    (c.role, c.over) = (None, true);
                    out.close.push((*i, closes));
                }
            }
            self.replies.remove(&key_of(&screen, false));
            self.forget_login(&screen, out);
            fx.events.push(unpaired(&screen, why));
        }
    }

    /// What this connection is answered when it asks to be paired as one that was a moment ago (#1024), and it is let in as that device.
    fn paired_lately(&mut self, id: Id, req: &str, text: &str) -> Option<Vec<String>> {
        let c = &self.clients[&id];
        let secure = c.secure;
        let (token, lines) = self.lately.answer(req, text, &c.from, secure, self.at)?;
        // not when it has been forgotten since
        let (name, role) = self.pairing.screen(&token, secure).map(|s| (s.name.clone(), s.role))?;
        self.let_in_as(id, &name, &token, role);
        eprintln!("the device {name:?} had not heard that it was paired, and is told again");
        Some(lines)
    }

    /// A screen has paired by a PIN or a link, with a name of its own: the reply's JSON.
    fn paired_as(&mut self, id: Id, p: &pair::Paired, fx: &mut Fx, out: &mut Out) -> String {
        self.save_screens(out);
        let secure = self.clients.get(&id).is_some_and(|c| c.secure);
        self.let_in_as(id, &p.name, &p.token, p.role);
        let mut v = json!({"name": p.name, "readonly": p.role == Role::Viewer, "role": p.role, "by": p.by});
        self.put_left(&mut v, &p.name, secure);
        fx.ev("PAIRED", v.clone());
        v["token"] = p.token.as_str().into();
        if let Some(u) = self.pairing.user_at(&p.name, secure) {
            v["user"] = u.into();
        }
        v.to_string()
    }

    /// One has paired by a password, and takes the place of the one that had its name: the reply's JSON.
    fn paired_anew(&mut self, id: Id, p: &pair::Paired, fx: &mut Fx, out: &mut Out) -> String {
        let screen = p.name.as_str();
        let secure = self.clients.get(&id).is_some_and(|c| c.secure);
        // A screen paired again under this name: its old token is gone, and so is its connection. On a box one that
        // paired over the other kind of way keeps both (#664).
        let by_way = self.pairing.is_by_way();
        for (i, c) in self.clients.iter_mut().filter(|(_, c)| !by_way || c.secure == secure) {
            if *i != id && c.screen.as_deref() == Some(screen) {
                (c.screen, c.key) = (None, None);
                if !c.trusted {
                    (c.role, c.over) = (None, true);
                    out.close.push((*i, "its device has paired anew"));
                }
            }
        }
        self.replies.remove(&key_of(screen, false));
        self.forget_login(screen, out);
        self.paired_as(id, p, fx, out)
    }

    /// `ROLE`: it counts at once, on the connections there are too.
    fn set_role(&mut self, id: Id, name: &str, screen: &str, role: Role, fx: &mut Fx, out: &mut Out) -> Vec<String> {
        if role < Role::Admin && self.pairing.last_admin(screen) && !self.clients[&id].trusted {
            return vec![self.refused(id, 403, name, msg!("refused.last_admin"))];
        }
        if self.pairing.screens().iter().any(|s| s.name == screen && s.user.is_some()) {
            return vec![self.refused(id, 403, name, msg!("refused.users_role"))];
        }
        let was = self.pairing.screens().iter().filter(|s| s.name == screen).map(|s| s.role).max();
        if let Err(code) = self.pairing.set_role(screen, role) {
            return vec![format!("{code} {name} ERROR")];
        }
        eprintln!("the device {screen:?} is {} now, by {}", role.as_str(), self.who(id));
        self.save_screens(out);
        self.is_now(screen, None, was, role, fx);
        vec![format!("202 {name} OK")]
    }

    /// What a screen may do counts at once. `secure`: only by that kind of way.
    fn is_now(&mut self, screen: &str, secure: Option<bool>, was: Option<Role>, role: Role, fx: &mut Fx) {
        let its = |c: &&mut Client| c.screen.as_deref() == Some(screen) && !c.trusted && secure.is_none_or(|s| s == c.secure);
        for c in self.clients.values_mut().filter(its) {
            c.role = Some(role);
            if role < Role::Dj {
                c.topics.remove(&Topic::Health);
            }
        }
        if role < Role::Admin {
            self.replies.remove(&key_of(screen, false));
        }
        if role >= Role::Dj && self.pairing.is_by_way() {
            fx.ev("KEEP", json!({"name": screen, "left": null})); // those are kept
        }
        // Every screen hears it, and the one it is about knows its name.
        fx.ev("ROLE", json!({"name": screen, "role": role}));
        // for those from before the roles
        if (was == Some(Role::Admin)) != (role == Role::Admin) {
            fx.ev("ADMIN", json!({"name": screen, "admin": role == Role::Admin}));
        }
    }

    /// On a box: for how long this screen is let in, in seconds, null when it is kept (#770).
    fn put_left(&self, v: &mut Value, screen: &str, secure: bool) {
        if self.pairing.is_by_way() {
            v["left"] = self.pairing.left(screen, secure).into();
        }
    }

    /// The time of those who are let in for a time goes on, and those whose time is over are forgotten (#770).
    fn lend(&mut self, now: u64, out: &mut Out) {
        if !self.pairing.is_by_way() {
            return;
        }
        let clock = (self.clock)(now);
        let here: Vec<(&str, bool)> = self.clients.values().filter_map(|c| Some((c.screen.as_deref()?, c.secure))).collect();
        let lent = self.pairing.lend(&here, clock.sure.then_some(clock.ms / 1000), now);
        if lent.save {
            self.save_screens(out);
        }
        for screen in lent.over {
            eprintln!("forgot the device {screen:?}: its 6 hours are over");
            self.forget_login(&screen, out);
            self.send(Fx { events: vec![unpaired(&screen, "time")], ..Fx::default() }, out);
        }
    }

    /// The PIN for a new device, and how long it is good for ([`Pairing::pin`]).
    pub fn pin(&mut self, now: u64) -> (Option<String>, u64) {
        self.pairing.pin(now)
    }

    /// The paired screen with this token, on such a connection: its name, and what it may do.
    pub fn paired(&self, token: &str, secure: bool) -> Option<(&str, Role)> {
        self.pairing.screen(token, secure).map(|s| (s.name.as_str(), s.role))
    }

    fn events(&mut self, events: Vec<Event>) -> Out {
        let mut out = Out::default();
        self.send(Fx { events, ..Fx::default() }, &mut out);
        out
    }

    /// Send events to the screens subscribed to their topics, with their `seq` and the server's `rev`.
    fn send(&mut self, fx: Fx, out: &mut Out) {
        let (session, game) = (&self.session, &self.game);
        let about = || {
            let g = game.json();
            json!({"session": session, "game": g["game"], "home": g["home"]["name"], "away": g["away"]["name"]})
        };
        self.plays.follow(&fx, &self.core, &about, self.at, &self.clock);
        self.audio(fx.audio, out);
        let changed = !fx.events.is_empty();
        self.hear(&fx.events);
        for e in fx.events {
            self.rev += 1;
            self.broadcast(&e, true, out);
        }
        for w in fx.warnings {
            self.warn_into(w, out);
        }
        if changed {
            self.persist(out);
        }
        self.automate(out);
    }

    /// Something for the scripts to hear, when there are any.
    fn happen(&mut self, event: &'static str, body: Value) {
        if self.automating || !self.automation.is_empty() {
            self.happened.push_back((event, body, self.led.clone()));
        }
    }

    /// What the events say of the lanes and the game, for the scripts.
    fn hear(&mut self, events: &[Event]) {
        if events.is_empty() {
            return;
        }
        let s = |e: &Event, k: &str| e.body.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        for e in events.iter().filter(|e| matches!(e.name, "PLAY" | "END")) {
            let lane = s(e, "layer");
            if line::parse_addr(&lane).is_none_or(|a| a.channel == line::PFL) {
                continue;
            }
            let title = self.core.file(&s(e, "clip")).and_then(|i| i.title.clone());
            let mut body = json!({"lane": lane, "clip": s(e, "clip"), "title": title});
            if e.name == "PLAY" {
                if e.body.get("preview").is_some() {
                    self.previews.insert(lane);
                } else {
                    self.previews.remove(&lane);
                    self.happen("song_start", body);
                }
            } else if !self.previews.remove(&lane) {
                let again = events.iter().any(|p| p.name == "PLAY" && s(p, "layer") == lane);
                body["why"] = match s(e, "reason").as_str() {
                    // another lane was started over it, or another song in its own lane
                    "REPLACED" if !again => "covered".into(),
                    r => r.to_lowercase().into(),
                };
                self.happen("song_end", body);
            }
        }
        for e in events.iter().filter(|e| e.name == "HANDOVER") {
            // not as the operator asked for it
            let own = |o: &&Event| o.name == "END" && o.body.get("layer") == e.body.get("layer");
            if !events.iter().find(own).is_some_and(|o| s(o, "reason") == "STOPPED") {
                self.happen(HANDED, json!({"lane": s(e, "layer")}));
            }
        }
        let heard: BTreeSet<String> = self
            .core
            .arena()
            .flat_map(|(c, ch)| ch.lanes.iter().map(move |(n, l)| (Addr { channel: *c, layer: Some(*n) }, l)))
            .filter(|(_, l)| l.fg.as_ref().is_some_and(|f| f.run == Run::Running && !f.preview))
            .map(|(a, _)| a.to_string())
            .collect();
        let was = std::mem::replace(&mut self.sounding, heard.clone());
        for (event, lanes) in [("lane_stop", was.difference(&heard)), ("lane_start", heard.difference(&was))] {
            for lane in lanes {
                self.happen(event, json!({"lane": lane}));
            }
        }
        if events.iter().any(|e| matches!(e.name, "STATE" | "MATCHGAME")) {
            if events.iter().any(|e| e.name == "MATCHGAME") {
                self.health.new_game();
            }
            self.see_game(true);
        } else if events.iter().any(|e| matches!(e.name, "MATCHINFO" | "MATCH")) {
            self.see_game(false);
        }
        if events.iter().any(|e| matches!(e.name, "LANE" | "STATE")) {
            self.happen(LANES, Value::Null);
        }
    }

    /// The game is as it is now; what is new of it happened, unless this is `another` game, or what was missed for a while.
    fn see_game(&mut self, another: bool) {
        let t = &self.game.time;
        let left = t.left(&self.game.format);
        let overtime = t.period > self.game.format.periods;
        let mut now =
            Seen { period: t.period, ended: left == Some(0) || t.final_, clock: t.clock.clone(), running: self.game.runs(), ..Seen::default() };
        let (last, score) = (t.final_, json!({"home": t.score.0, "away": t.score.1}));
        let mut news: Vec<(&'static str, Value)> = Vec::new();
        if let Some(site) = self.game.site() {
            let goals = site.score;
            let of = |home: bool| self.game.given(home).into_iter().partition::<Vec<_>, _>(|g| g.minutes.is_some());
            let ((home, fouls_home), (away, fouls_away)) = (of(true), of(false));
            now.goals = goals;
            now.penalties = (home.len(), away.len());
            now.timeouts = site.timeouts;
            now.fouls = (fouls_home.len(), fouls_away.len());
            let was = &self.seen;
            let mark = |g: &Given| format!("{} {} {:?} {:?}", g.team, g.clock, g.number, g.minutes);
            // As many as there are more of now, wherever the site has put them (#689). What was only corrected is there too, so the
            // new ones are first of all those that nothing is known of.
            let more = |all: &[Given], had: usize| {
                let known = |g: &Given| (was.marks.contains(&mark(g)), was.ids.contains(g.id));
                let mut at: Vec<usize> = (0..all.len()).rev().collect();
                at.sort_by_key(|i| known(&all[*i]));
                at.truncate(all.len().saturating_sub(had));
                at.sort_unstable();
                at
            };
            for g in home.iter().chain(&away).chain(&fouls_home).chain(&fouls_away) {
                now.ids.insert(g.id.to_string());
                now.marks.insert(mark(g));
            }
            for (side, is, had) in [("home", goals.0, was.goals.0), ("away", goals.1, was.goals.1)] {
                if is > had {
                    // the number and not the name, which would end up in a log (RP-50)
                    let (points, number) = self.game.scored(side == "home", is).unwrap_or((is - had, None));
                    news.push(("goal", json!({"side": side, "score": {"home": goals.0, "away": goals.1}, "number": number, "points": points})));
                }
            }
            for (side, all, had) in [("home", home, was.penalties.0), ("away", away, was.penalties.1)] {
                for p in more(&all, had).into_iter().map(|i| all[i]) {
                    news.push(("penalty", json!({"side": side, "team": p.team, "number": p.number.map(|n| n.to_string()), "minutes": p.minutes})));
                }
            }
            for (side, is, had) in [("home", now.timeouts.0, was.timeouts.0), ("away", now.timeouts.1, was.timeouts.1)] {
                if is > had {
                    news.push(("timeout", json!({"side": side, "taken": is})));
                }
            }
            for (side, all, had) in [("home", fouls_home, was.fouls.0), ("away", fouls_away, was.fouls.1)] {
                for f in more(&all, had).into_iter().map(|i| all[i]) {
                    news.push(("foul", json!({"side": side, "number": f.number})));
                }
            }
        }
        let was = &self.seen;
        let end = |period: u32| {
            let whole = last || period >= self.game.format.periods;
            ("period_end", json!({"period": period, "overtime": period > self.game.format.periods, "last": whole, "final": last, "score": score}))
        };
        if now.period > was.period {
            if was.period > 0 && !was.ended {
                news.push(end(was.period));
            }
            news.push(("period_start", json!({"period": now.period, "overtime": overtime})));
            if now.ended {
                news.push(end(now.period));
            }
        } else if now.period == was.period && now.ended && !was.ended && now.period > 0 {
            news.push(end(now.period));
        }
        if now.clock != was.clock && now.clock.is_some() || now.running != was.running && now.running.is_some() {
            news.push(("clock", json!({"period": now.period, "overtime": overtime, "clock": now.clock, "left": left, "running": now.running})));
        }
        if !another {
            now.goals = (now.goals.0.max(was.goals.0), now.goals.1.max(was.goals.1));
            now.penalties = (now.penalties.0.max(was.penalties.0), now.penalties.1.max(was.penalties.1));
            now.timeouts = (now.timeouts.0.max(was.timeouts.0), now.timeouts.1.max(was.timeouts.1));
            now.fouls = (now.fouls.0.max(was.fouls.0), now.fouls.1.max(was.fouls.1));
            now.ids.extend(std::mem::take(&mut self.seen.ids));
            now.marks.extend(std::mem::take(&mut self.seen.marks));
            for (event, body) in news {
                self.happen(event, body);
            }
        }
        self.seen = now;
    }

    /// What holds now, as `ovdj.state()` gives it: times in seconds.
    fn for_scripts(&self) -> Value {
        let s = |ms: u64| ms as f64 / 1000.0;
        let mut lanes = Map::new();
        for (c, ch) in self.core.arena() {
            for (n, l) in &ch.lanes {
                let a = Addr { channel: *c, layer: Some(*n) }.to_string();
                let mut v = json!({"lane": a, "bus": c, "name": l.name, "state": "stopped", "next": l.bg.as_ref().map(|b| &b.clip)});
                if let Some(f) = &l.fg {
                    let at = f.position(self.at);
                    v["state"] = match f.run {
                        _ if f.preview => "preview",
                        Run::Running => "playing",
                        Run::Paused => "paused",
                        Run::Suspended { .. } => "covered",
                    }
                    .into();
                    v["clip"] = f.clip.as_str().into();
                    v["title"] = self.core.file(&f.clip).and_then(|i| i.title.clone()).into();
                    (v["position"], v["length"], v["left"]) = (s(at).into(), s(f.length).into(), s(f.length.saturating_sub(at)).into());
                }
                lanes.insert(a, v);
            }
        }
        let t = &self.game.time;
        let g = self.game.json();
        let (wall, start) = self.today();
        let gone = t.clock.as_deref().map_or(0, crate::words::secs);
        let penalties: Vec<Value> = t
            .running_penalties()
            .map(|p| {
                let number = p.number.as_ref().and_then(|n| n.parse::<u32>().ok());
                json!({"side": p.side, "number": number, "minutes": p.minutes, "ends": crate::words::secs(&p.end), "left": crate::words::secs(&p.end).saturating_sub(gone)})
            })
            .collect();
        json!({
            "wall": wall, "start": start, "penalties": penalties, "intermission": self.game.format.intermission, "periods": self.game.format.periods, "sport": self.core.sport, "transition": ports::in_seconds(self.core.transition.json()),
            "lanes": lanes, "score": {"home": t.score.0, "away": t.score.1}, "period": t.period,
            "overtime": t.period > self.game.format.periods, "clock": t.clock, "left": t.left(&self.game.format), "running": self.game.runs(), "final": t.final_,
            "home": g["home"]["name"], "away": g["away"]["name"],
        })
    }

    /// Does `what` with the automation, which reaches the rest of the hub meanwhile. Not from within a script.
    fn with_automation<T>(&mut self, out: &mut Out, what: impl FnOnce(&mut dyn Scripts, &mut dyn Host, u64, &str) -> T) -> T {
        debug_assert!(!self.automating);
        self.automating = true;
        let none = self.automation.stand_in();
        let mut a = std::mem::replace(&mut self.automation, none);
        let (now, at) = (self.at, (self.clock)(self.at).text);
        let done = what(&mut *a, &mut Reach { hub: self, out }, now, &at);
        self.automation = a;
        (self.automating, self.touched) = (false, true);
        done
    }

    /// The automation gets the hand-over that this lane has now, or every one there is.
    fn thens(&mut self, lane: Option<Addr>) {
        let all = self.core.arena().flat_map(|(c, ch)| ch.lanes.iter().map(move |(n, l)| (Addr { channel: *c, layer: Some(*n) }, l)));
        let are: Vec<Addr> = all.filter(|(a, l)| lane.map_or(l.then.is_some(), |x| x == *a)).map(|(a, _)| a).collect();
        self.happened.extend(are.into_iter().map(|a| (THEN, a.to_string().into(), Led::new())));
    }

    /// The scripts hear of the songs that are about to end, before they do; of those of `now` whatever is left of them.
    fn ask(&mut self, now: impl Fn(Addr) -> bool, failed: bool, out: &mut Out) {
        if self.automating || self.automation.is_empty() {
            return;
        }
        for (lane, clip, left) in self.core.to_ask(self.at, |a, _| now(a)) {
            let title = self.core.file(&clip).and_then(|i| i.title.clone());
            let body = json!({"lane": lane.to_string(), "clip": clip, "title": title, "left": left as f64 / 1000.0, "failed": failed && now(lane)});
            self.with_automation(out, |a, h, now, at| a.ending(lane, &body, h, now, at));
        }
    }

    /// The scripts hear what happened, and what that leads to, until nothing more happens: each may send only so many commands.
    fn automate(&mut self, out: &mut Out) {
        if self.automating || self.telling || !self.touched && self.happened.is_empty() && !self.automation.due(self.at) {
            return;
        }
        self.telling = true;
        self.with_automation(out, |a, h, now, at| a.timers(now, h, at));
        loop {
            while let Some((event, body, led)) = self.happened.pop_front() {
                let lane = |v: &Value| v.as_str().and_then(line::parse_addr);
                let then = lane(&body).filter(|_| event == THEN).and_then(|a| Some((a, self.core.at(a)?.then)));
                self.with_automation(out, |a, h, now, at| match event {
                    LANES => a.lanes_changed(h, now, at),
                    THEN => then.into_iter().for_each(|(lane, then)| a.hand_over(lane, then, h, now, at)),
                    REMOVED => lane(&body).into_iter().for_each(|l| a.lane_removed(l)),
                    HANDED => lane(&body["lane"]).into_iter().for_each(|l| a.handed(l, at)),
                    _ => a.fire(event, &body, led, h, now, at),
                });
            }
            if !self.automation.changed() {
                break;
            }
            // the lanes have the hand-overs that the instances do, and nothing is said of a song yet
            self.core.ask_again();
            let fx = self.core.hand_overs(&self.automation.hand_overs(), self.at);
            self.send(fx, out);
        }
        (self.touched, self.telling) = (false, false);
        self.tell_automation(out);
        if std::mem::take(&mut self.unsaved) {
            self.persist(out);
        }
    }

    /// `AUTOMATIONSCRIPTS` when there are others, `AUTOMATIONLOG` for each new line of the log, and `AUTOMATION` with every
    /// instance when one is news.
    fn tell_automation(&mut self, out: &mut Out) {
        if std::mem::take(&mut self.new_scripts) {
            self.rev += 1;
            let body = Map::from_iter([("scripts".to_string(), self.automation.scripts().len().into())]);
            self.broadcast(&Event { name: "AUTOMATIONSCRIPTS", topic: Topic::State, body }, true, out);
        }
        for l in self.automation.news() {
            self.rev += 1;
            self.broadcast(&Event { name: "AUTOMATIONLOG", topic: Topic::State, body: l.0 }, true, out);
        }
        let now = self.automation.json();
        if now != self.told_automation {
            for i in now.as_array().into_iter().flatten().filter(|i| i["error_id"] == "automation.failed") {
                let ran = |b: &&Value| b["id"] == i["id"] && b["error"].is_null();
                if self.told_automation.as_array().is_some_and(|b| b.iter().any(|b| ran(&b))) {
                    out.notices.push(msg!("notice.script", name = i["script"].as_str().unwrap_or_default()));
                }
            }
            self.rev += 1;
            let body = Map::from_iter([("instances".to_string(), now.clone())]);
            self.told_automation = now;
            self.broadcast(&Event { name: "AUTOMATION", topic: Topic::State, body }, true, out);
        }
    }

    /// `ALERT` for each alert that is new or another than it was, and for each that is over (#414). A new one that asks for it is
    /// heard as a chime in the headphones, and nowhere else.
    fn tell_alerts(&mut self, out: &mut Out) {
        let now = self.automation.alerts(self.at);
        if now.is_empty() && self.told_alerts.is_empty() {
            return;
        }
        let is: BTreeMap<String, (u64, Value)> = now.iter().map(|(id, ends, _, v)| (id.clone(), (*ends, v.clone()))).collect();
        let was = std::mem::replace(&mut self.told_alerts, is.clone());
        let over = was.keys().filter(|id| !is.contains_key(*id)).map(|id| json!({"id": id, "over": true}));
        // the same moment said again some ms later is not news
        let same = |id: &str, ends: u64, v: &Value| was.get(id).is_some_and(|(e, w)| w == v && e.abs_diff(ends) < 300);
        let news: Vec<Value> =
            over.chain(now.iter().filter(|(id, ends, _, v)| !same(id, *ends, v)).map(|a| alert_as_of(a.clone(), self.at))).collect();
        let mut fx = Fx::default();
        if self.core.channels.contains_key(&line::PFL) && now.iter().any(|(id, .., v)| !was.contains_key(id) && v["chime"] == true) {
            fx.audio.push(Audio::Chime);
        }
        self.send(fx, out);
        for v in news {
            self.rev += 1;
            let Value::Object(body) = v else { continue };
            self.broadcast(&Event { name: "ALERT", topic: Topic::State, body }, true, out);
        }
    }

    /// The venue's own scripts as they are in their folder (ID and text): told as `AUTOMATIONSCRIPTS` when it is news, and those
    /// that run start again.
    pub fn scripts(&mut self, texts: &[(String, String)], now: u64) -> Out {
        let mut out = self.tick(now);
        if self.with_automation(&mut out, |a, h, now, at| a.own(texts, h, now, at)) {
            self.new_scripts = true;
        }
        self.automate(&mut out);
        out
    }

    /// `AUTOMATION …` (#335).
    fn automation_op(&mut self, op: AutomationOp, out: &mut Out) -> Result<Reply, ports::Refused> {
        let gone = |script: &str| (404, msg!("automation.script_gone", script = script));
        Ok(match op {
            AutomationOp::Info => {
                let a = &self.automation;
                Reply::One(json!({"folder": self.scripts_folder, "scripts": a.scripts().len(), "instances": a.count()}).to_string())
            }
            AutomationOp::Scripts => Reply::List(self.automation.scripts().iter().map(Value::to_string).collect()),
            AutomationOp::Script(id) => Reply::One(self.automation.script(&id).ok_or_else(|| gone(&id))?.to_string()),
            AutomationOp::List => Reply::List(self.automation.json().as_array().into_iter().flatten().map(Value::to_string).collect()),
            AutomationOp::Add { script, set } => {
                let is = Saved {
                    id: None,
                    script,
                    name: set.name.filter(|n| !n.is_empty()),
                    on: set.on.unwrap_or(true),
                    params: set.params.unwrap_or_default().into_iter().filter(|(_, v)| !v.is_null()).collect(),
                };
                let added = self.with_automation(out, |a, h, now, at| a.add(is, h, now, at))?;
                Reply::One(added.to_string())
            }
            AutomationOp::Set { id, set } => {
                self.with_automation(out, |a, h, now, at| a.set(id, set.name.as_deref(), set.on, set.params, h, now, at))?;
                Reply::Ok
            }
            AutomationOp::Remove(id) => {
                self.automation.remove(id)?;
                self.touched = true;
                Reply::Ok
            }
            AutomationOp::Run(id) => {
                self.with_automation(out, |a, h, now, at| a.run(id, h, now, at))?;
                Reply::Ok
            }
            AutomationOp::Log(n) => Reply::List(self.automation.log(n.unwrap_or(100)).into_iter().map(|e| Value::Object(e.0).to_string()).collect()),
        })
    }

    fn broadcast(&mut self, e: &Event, change: bool, out: &mut Out) {
        let rev = self.rev;
        for (id, c) in self.clients.iter_mut().filter(|(_, c)| c.topics.contains(&e.topic)) {
            c.seq += 1;
            let mut body = Map::new();
            body.insert("seq".into(), c.seq.into());
            if change {
                body.insert("rev".into(), rev.into());
            }
            body.extend(e.body.clone());
            out.lines.push((*id, format!("101 {}", e.name)));
            out.lines.push((*id, Value::Object(body).to_string()));
        }
    }

    /// The songs the server holds, for a DJ who plans somewhere else (#177): only what the files say, so nothing of Spotify's.
    fn export(&self, venue: &str, now: u64) -> Value {
        let songs: Vec<Value> = self
            .core
            .media
            .iter()
            .filter(|(c, _)| !streams(c))
            .map(|(clip, i)| {
                let title = i.title.as_deref().unwrap_or(clip.rsplit('/').next().unwrap_or(clip));
                let mut v = json!({"clip": clip, "title": title, "length": i.length});
                for (key, x) in [("artist", &i.artist), ("isrc", &i.isrc), ("mark", &i.mark)] {
                    if let Some(x) = x {
                        v[key] = x.as_str().into();
                    }
                }
                v
            })
            .collect();
        json!({"format": "ovdj-songs", "version": 1, "venue": venue, "made": self.wall(now), "songs": songs})
    }

    /// The DJ says which Spotify track a file is, or that it has none (#176). Kept by the file's mark, at once; screens that
    /// know the file ask `CINF` again. Nothing more of the track is asked or kept: its length comes when it is cued.
    fn match_file(&mut self, clip: &str, to: Option<&str>, fx: &mut Fx) -> Result<(), u16> {
        let file = self.core.file(clip).ok_or(404u16)?;
        let (mark, length) = (file.mark.clone().ok_or(403u16)?, file.length);
        let uri = match to {
            None => None,
            Some(l) => Some(spotify::parse_link(l).filter(|l| l.kind == spotify::Kind::Track).ok_or(403u16)?.uri()),
        };
        // Only whether it is as long as the file is kept, not how long: points set on it are right for the file only then.
        let ms = uri.as_ref().and_then(|u| self.found.get(u).copied().or_else(|| self.core.media.get(u).map(|i| i.length)));
        let other = uri.is_some() && ms.is_none_or(|ms| ms.abs_diff(length) > gametype::AGREE);
        let marked = if other { self.core.other.insert(mark.clone()) } else { self.core.other.remove(&mark) };
        let was = match &uri {
            Some(u) => self.core.matches.insert(mark, u.clone()),
            None => self.core.matches.remove(&mark),
        };
        if was == uri && !marked {
            return Ok(());
        }
        let json =
            serde_json::to_string(&state::Matches { version: state::VERSION, matches: self.core.matches.clone(), other: self.core.other.clone() })
                .expect("matches as JSON");
        if let Err(e) = self.store.put_matches(json) {
            fx.warnings.push(msg!("save.failed", why = e));
        }
        // A venue's song can be heard now, or no more.
        self.core.venues_changed(fx);
        self.core.track_changed(clip, fx);
        let Value::Object(body) = json!({"added": [clip], "removed": [], "renamed": []}) else { unreachable!() };
        fx.events.push(Event { name: "MEDIA", topic: Topic::State, body });
        Ok(())
    }

    /// `VENUE` (#178). A change is kept at once, and told as `VENUE` on STATE: the songs are to be asked for again.
    fn venue_op(&mut self, op: VenueOp, fx: &mut Fx) -> Result<Reply, u16> {
        let reply = match op {
            VenueOp::List => return Ok(Reply::List(self.core.venues.json().iter().map(Value::to_string).collect())),
            VenueOp::Import(json) => {
                let list = venues::parse(&json).map_err(|e| {
                    eprintln!("VENUE IMPORT: {e}");
                    403u16
                })?;
                let said = json!({"venue": list.venue, "made": list.made, "songs": list.songs.len()});
                self.core.venues.put(list);
                Reply::One(said.to_string())
            }
            VenueOp::Use(v) => self.core.venues.plan_for(v.as_deref()).then_some(Reply::Ok).ok_or(404u16)?,
            VenueOp::Remove(v) => self.core.venues.remove(&v).then_some(Reply::Ok).ok_or(404u16)?,
        };
        self.core.venues.version = 1;
        if let Err(e) = self.store.put_venues(serde_json::to_string(&self.core.venues).expect("venues as JSON")) {
            fx.warnings.push(msg!("save.failed", why = e));
        }
        let Value::Object(body) = json!({"venues": self.core.venues.json()}) else { unreachable!() };
        fx.events.push(Event { name: "VENUE", topic: Topic::State, body });
        self.core.venues_changed(fx);
        Ok(reply)
    }

    /// The audio instructions as the sound edge takes them: a venue's song is played by the Spotify track confirmed for it.
    pub fn for_the_edge(&self, audio: Vec<Audio>) -> Vec<Audio> {
        let own = |clip: String| self.core.track_of(&clip).to_string();
        audio
            .into_iter()
            .map(|a| match a {
                Audio::Start { lane, clip, from, fade_in } => Audio::Start { lane, clip: own(clip), from, fade_in },
                Audio::Cue { lane, clip, from } => Audio::Cue { lane, clip: own(clip), from },
                Audio::Ready { lane, song } => Audio::Ready { lane, song: song.map(|(clip, from)| (own(clip), from)) },
                Audio::Gain { clip, db } => Audio::Gain { clip: own(clip), db },
                Audio::Levels { clip, points } => Audio::Levels { clip: own(clip), points },
                a => a,
            })
            .collect()
    }

    /// Spotify's status changed: `101 STREAMING` (with `"service":"spotify"`) on STATE when it is news.
    pub fn spotify_status(&mut self, status: Value, now: u64) -> Out {
        let mut out = self.tick(now);
        if status != self.spotify {
            // Spotify is ready now: the streaming tracks known without a cover (learned before #82) are looked
            // up again, once each, for their art. Demo tracks have none to find.
            if status["state"] == "ready" && self.spotify["state"] != "ready" {
                for clip in self.core.media.iter().filter(|(c, i)| is_spotify(c) && i.art.is_none() && !spotify::is_demo(c)).map(|(c, _)| c.clone()) {
                    if self.art_asked.insert(clip.clone()) {
                        out.jobs.push(Job { client: 0, req: None, name: "STREAMING".into(), op: JobOp::Learn(clip) });
                    }
                }
            }
            self.core.no_spotify = match status["state"].as_str() {
                Some("ready") => Value::Null,
                Some("out") => msg!("spotify.not_logged_in").into(),
                _ if status["text_id"].is_null() => status["text"].clone(),
                _ => json!({"id": status["text_id"], "values": status["text_values"], "text": status["text"]}),
            };
            self.spotify = status.clone();
            let Value::Object(body) = status else { return out };
            self.send(Fx { events: vec![Event { name: "STREAMING", topic: Topic::State, body }], ..Fx::default() }, &mut out);
            // kept for a device that was forgotten while the engine did not see it, or with a damaged list
            if let Some(d) = self.spotify["device"].as_str().filter(|d| self.pairing.screens().iter().all(|s| s.name != *d)) {
                self.forget_login(d, &mut out);
            }
            self.open_login(&mut out);
        }
        out
    }

    /// A portable box: only there the network is the engine's to change.
    fn on_a_box(&self) -> bool {
        !self.network.is_null()
    }

    fn screen(&self, id: Id) -> Option<String> {
        self.clients.get(&id)?.screen.clone()
    }

    /// The paired device of this connection, and what is made of its token.
    fn device(&self, id: Id) -> Option<(String, spotify::Key)> {
        let c = self.clients.get(&id)?;
        c.screen.clone().zip(c.key.clone())
    }

    /// Work for the Spotify edge that nobody asked for, so nobody is answered.
    fn of_itself(op: JobOp) -> Job {
        Job { client: 0, req: None, name: "STREAMING".into(), op }
    }

    /// A device is not paired any more, or anew: on a box the Spotify login that it made with a token now gone goes too (#733).
    fn forget_login(&self, device: &str, out: &mut Out) {
        if self.on_a_box() && self.spotify["state"] != "off" {
            out.jobs.push(Hub::of_itself(JobOp::Gone(device.into(), self.pairing.tokens(device))));
        }
    }

    /// A login kept over a restart waits for its device, the only one that has the key.
    fn open_login(&self, out: &mut Out) {
        if self.spotify["state"] != "out" || self.spotify["keep"] != true {
            return;
        }
        // it may be connected more than once, with different tokens
        let its = |c: &&Client| c.screen.is_some() && c.screen.as_deref() == self.spotify["device"].as_str();
        for (device, key) in self.clients.values().filter(its).filter_map(|c| c.screen.clone().zip(c.key.clone())) {
            out.jobs.push(Hub::of_itself(JobOp::Here(device, key)));
        }
    }

    /// A box's login that is not to be kept goes after some hours without its songs, or without its device.
    fn watch_login(&mut self, now: u64, out: &mut Out) {
        if !self.on_a_box() {
            return;
        }
        let there = ["connecting", "ready", "error"].iter().any(|s| self.spotify["state"] == *s) && self.spotify["keep"] == false;
        let device = self.spotify["device"].as_str().filter(|_| there);
        let ours = |a: Addr| self.core.at(a).and_then(|l| l.fg.as_ref()).is_some_and(|f| self.core.streams_here(&f.clip));
        let w = loan::Now {
            device,
            here: device.is_some() && self.clients.values().any(|c| c.screen.as_deref() == device),
            sounds: device.is_some() && self.core.running(now).into_iter().any(|(a, _)| ours(a)),
            on: device.is_some() && self.core.playing().into_iter().any(ours),
        };
        let whose = device.unwrap_or_default().to_string();
        let why = match self.loan.look(w, now) {
            None => return,
            Some(loan::Over::Idle) => msg!("spotify.left_idle", hours = loan::IDLE_H),
            Some(loan::Over::Away) => msg!("spotify.left_away", device = whose, hours = loan::AWAY_H),
        };
        eprintln!("spotify: {why}");
        out.jobs.push(Hub::of_itself(JobOp::Over(why)));
    }

    /// The network a kit is on (#147), told to every screen when it is news. Never its password.
    /// Without an `error` of its own it keeps the last change's.
    pub fn network(&mut self, mut network: Value, now: u64) -> Out {
        let mut out = self.tick(now);
        if network.get("error").is_none() {
            network["error"] = self.network["error"].clone();
            // with its words in the screen's language (#1049)
            for k in ["error_id", "error_values"] {
                if let Some(v) = self.network.get(k) {
                    network[k] = v.clone();
                }
            }
        }
        // on its own with a venue's to go to: that is gone
        let lost = network["venue"].as_str().filter(|_| network["wifi"] == "own");
        if let Some(venue) = lost.or(self.network["venue"].as_str()) {
            self.health.mark("network", Some(venue), lost.is_some(), now);
        }
        if network != self.network {
            self.network = network.clone();
            let Value::Object(body) = network else { return out };
            self.send(Fx { events: vec![Event { name: "NETWORK", topic: Topic::State, body }], ..Fx::default() }, &mut out);
        }
        out
    }

    /// The kit is on its way to the venue's network `venue`, or to its own (#655): no address yet.
    pub fn network_to(&mut self, venue: Option<&str>, now: u64) -> Out {
        let mut n = self.network.clone();
        n["wifi"] = if venue.is_some() { "venue" } else { "own" }.into();
        n["venue"] = json!(venue);
        n["address"] = Value::Null;
        n["error"] = Value::Null;
        if let Some(n) = n.as_object_mut() {
            n.remove("error_id");
            n.remove("error_values");
        }
        self.network(n, now)
    }

    /// What a kit says of its update (#490); every screen hears what is new.
    pub fn update(&mut self, mut update: Value, now: u64) -> Out {
        if let (Some(p), Some(u)) = (self.web_port, update.as_object_mut()) {
            u.insert("port".into(), p.into());
        }
        let mut out = self.tick(now);
        if update != self.update {
            self.update = update.clone();
            let Value::Object(body) = update else { return out };
            self.send(Fx { events: vec![Event { name: "UPDATE", topic: Topic::State, body }], ..Fx::default() }, &mut out);
        }
        out
    }

    /// How loud a box's sound card is now (#736); every screen hears what is new.
    pub fn output_level(&mut self, level: OutputLevel, now: u64) -> Out {
        let mut out = self.tick(now);
        if self.output_level != Some(level) {
            self.output_level = Some(level);
            let Value::Object(body) = json!({"level": level.word()}) else { return out };
            self.send(Fx { events: vec![Event { name: "OUTPUTLEVEL", topic: Topic::State, body }], ..Fx::default() }, &mut out);
        }
        out
    }

    /// A pairing link was opened in plain text on a network that is not the box's own, where anybody may listen (#764): it is good no more.
    pub fn spoil_link(&mut self, code: &str) -> Out {
        if self.pairing.spoil(code) {
            eprintln!("a pairing link was opened without encryption on a network that is not the box's own: it is good no more");
        }
        Out::default()
    }

    /// Where an update may be sent, once the port is open.
    pub fn web_port(&mut self, port: u16, now: u64) -> Out {
        self.web_port = Some(port);
        if self.update.is_null() { Out::default() } else { self.update(self.update.clone(), now) }
    }

    /// The time of day, s, and when the game followed begins if that is today, as `19:00`.
    fn today(&self) -> (f64, Option<&str>) {
        // `2026-12-25T18:12:30.500+01:00`, the computer's own time
        let clock = (self.clock)(self.at).text;
        let part = |i: usize| clock.get(i..i + 2).and_then(|p| p.parse::<f64>().ok()).unwrap_or(0.0);
        let wall = part(11) * 3600.0 + part(14) * 60.0 + clock.get(17..23).and_then(|p| p.parse::<f64>().ok()).unwrap_or(0.0);
        (wall, self.game.starts().and_then(|s| s.split_once(' ')).filter(|(day, _)| clock.starts_with(day)).map(|(_, time)| time))
    }

    /// `STATUS` (#532): how many screens follow the engine, whether one asks to be paired (#589), what plays, whether every channel can be
    /// heard, and whether a game is on. Of several songs it is the one in the lane that comes first.
    fn status(&self, now: u64) -> Value {
        let screens = self.clients.values().filter(|c| !c.topics.is_empty()).count();
        let asking = self.clients.values().any(|c| c.asks && c.role.is_none());
        let song = self.core.playing().into_iter().find_map(|a| self.core.at(a)?.fg.as_ref()).map(|f| {
            let length = Some(f.length).filter(|l| *l > 0);
            let file = self.core.file(&f.clip);
            let title = file.and_then(|i| i.title.as_deref()).unwrap_or(f.clip.rsplit('/').next().unwrap_or(&f.clip));
            json!({"clip": f.clip, "title": title, "artist": file.and_then(|i| i.artist.as_deref()), "position": f.position(now), "length": length})
        });
        let sound = self.core.channels.iter().all(|(id, c)| self.core.output_up(*id) || c.outputs.iter().all(|o| o.state == "off"));
        json!({"screens": screens, "asking": asking, "playing": song, "sound": sound, "game": self.game_on(now)})
    }

    /// Whether a game is under way. An intermission is part of it; one that was left at the 2nd period yesterday is not on.
    fn game_on(&self, now: u64) -> bool {
        let moved = || self.game_moved.is_some_and(|at| (self.clock)(now).ms.abs_diff(at) < BREAK);
        !self.game.time.final_ && (self.game.runs() == Some(true) || self.game.under_way() || moved())
    }

    /// Whether the computer has to stay awake (#767): a song plays, or a game is on.
    pub fn awake(&self, now: u64) -> bool {
        !self.core.running(now).is_empty() || self.game_on(now)
    }

    /// Whether the box may be taken down for an update (#490): nothing plays, no game is on, and none is about to start.
    fn quiet(&self, now: u64) -> bool {
        const SOON: f64 = 30.0 * 60.0;
        let (wall, start) = self.today();
        let soon = start.and_then(|s| s.split_once(':')).and_then(|(h, m)| Some(h.parse::<f64>().ok()? * 3600.0 + m.parse::<f64>().ok()? * 60.0));
        !self.playing() && !self.game_on(now) && !soon.is_some_and(|at| (at - SOON..at + SOON).contains(&wall))
    }

    /// Spotify could not play a track after it started: the lanes playing it end `FAILED`.
    pub fn spotify_failed(&mut self, clip: &str, now: u64) -> Out {
        let mut out = self.tick(now);
        let lanes: Vec<Addr> = self.core.running(now).into_iter().map(|(a, _)| a).collect();
        let fails: Vec<Addr> = lanes
            .into_iter()
            .filter(|a| self.core.at(*a).and_then(|l| l.fg.as_ref()).is_some_and(|f| self.core.plays_track(&f.clip, clip)))
            .collect();
        self.ask(|a| fails.contains(&a), true, &mut out);
        let fx = self.core.spotify_failed(clip, now);
        self.send(fx, &mut out);
        out
    }

    /// The Spotify edge finished a job: the reply goes to the screen that asked (remembered for its `REQ`).
    /// Tracks it found go into the media index, so their lengths are known from now on.
    pub fn spotify_done(&mut self, job: Job, done: Done, now: u64) -> Out {
        let mut out = self.tick(now);
        if let Done::Tracks(ts) = &done {
            let mut new = false;
            let mut covers = Vec::new();
            for t in ts {
                // when it was first seen stays
                let added = self.core.media.get(&t.uri).map_or_else(|| if self.born > 0 { self.born + now / 1000 } else { 0 }, |o| o.added);
                let info = ClipInfo {
                    added,
                    length: t.ms,
                    title: Some(t.title.clone()),
                    artist: Some(t.artist.clone()),
                    art: t.art.clone(),
                    ..Default::default()
                };
                let old = self.core.media.insert(t.uri.clone(), info.clone());
                // A known track with a new cover (#82): screens that know it ask `CINF` again. One of a lane whose length is
                // news (#135): they read the lane's time again.
                let longer = old.as_ref().is_none_or(|o| o.length != info.length) && self.core.on_a_lane(&t.uri);
                if longer || old.as_ref().is_some_and(|o| o.art != info.art && info.art.is_some()) {
                    covers.push(t.uri.clone());
                }
                new |= old.is_none_or(|old| old != info);
            }
            if !covers.is_empty() {
                let body = json!({"added": covers, "removed": [], "renamed": []});
                let Value::Object(body) = body else { unreachable!() };
                self.send(Fx { events: vec![Event { name: "MEDIA", topic: Topic::State, body }], ..Fx::default() }, &mut out);
            }
            // Kept for the next start (#42).
            if new {
                let json =
                    serde_json::to_string(&state::Tracks { version: state::VERSION, tracks: self.streaming_tracks() }).expect("tracks as JSON");
                if let Err(e) = self.store.put_tracks(json) {
                    eprintln!("{e}");
                }
            }
        }
        let name = job.name.as_str();
        let refused = |code: u16| vec![format!("{code} {name} {}", if code >= 500 { "FAILED" } else { "ERROR" })];
        let mut fx = Fx::default();
        let picture = matches!(job.op, JobOp::Thumbnail(_) | JobOp::PlayLog(..));
        let mut reply = match (job.op, done) {
            // Nothing to answer: the length is known now (or the track stays unknown, and PLAY says 404).
            (JobOp::Learn(_) | JobOp::Here(..) | JobOp::Gone(..) | JobOp::Over(_), _) => Vec::new(),
            (JobOp::Password(Tried { user: Some(user), against, name: screen, .. }), Done::Ok) => {
                let its = self.its(job.client).map(|(s, _)| s);
                let secure = self.clients.get(&job.client).filter(|c| !c.over).map(|c| c.secure);
                let from = self.clients.get(&job.client).map(|c| c.from.clone()).unwrap_or_default();
                let wall = self.wall(now);
                let p = secure.ok_or(LogIn::Wrong).and_then(|s| self.pairing.log_in(&against, &user, &screen, its.as_deref(), &from, s, wall));
                match p {
                    Ok(p) => {
                        eprintln!("the user {user:?} logged in on the device {:?}, as {}", p.name, p.role.as_str());
                        vec![format!("201 {name} OK"), self.paired_anew(job.client, &p, &mut fx, &mut out)]
                    }
                    Err(LogIn::Wrong) => refused(403),
                    Err(LogIn::LastAdmin) => vec![self.refused(job.client, 403, name, msg!("refused.last_admin"))],
                }
            }
            (JobOp::Password(t), Done::Ok) => {
                // gone meanwhile: nobody is there to have the token
                let secure = self.clients.get(&job.client).map(|c| c.secure);
                match secure.ok_or(PairError::Wrong).and_then(|s| self.pairing.pair_by_password(&t.against, &t.name, s, self.wall(now))) {
                    Ok(token) => {
                        eprintln!("paired the device {:?} by the password", t.name);
                        let p = pair::Paired { name: t.name, token, role: Role::Admin, by: None };
                        vec![format!("201 {name} OK"), self.paired_anew(job.client, &p, &mut fx, &mut out)]
                    }
                    Err(e) => refused(e.code()),
                }
            }
            (JobOp::Password(_) | JobOp::NewPassword(NewPassword { old: Some(_), .. }), done @ Done::Refused(_)) => {
                if self.refused.write(now) {
                    eprintln!("refused: a wrong password");
                }
                // Tries that came at once are looked at in turn: it is said once.
                let from = self.clients.get(&job.client).map(|c| c.from.clone()).unwrap_or_default();
                let (left, to_all) = self.pairing.password_shut(&from, now);
                let told = self.told_shut.as_ref() == Some(&(from.clone(), to_all));
                if left > 0 && !told {
                    let minutes = left.div_ceil(60_000);
                    let why = if to_all {
                        msg!("pairing.password_closed", minutes = minutes)
                    } else {
                        msg!("pairing.password_closed_to_one", minutes = minutes)
                    };
                    self.warn_into(why, &mut out);
                }
                self.told_shut = (left > 0).then_some((from, to_all));
                vec![self.refused(job.client, if let Done::Refused(c) = done { c } else { 403 }, name, msg!("refused.password"))]
            }
            (JobOp::NewPassword(n), Done::Hashed(h)) => {
                // whoever asked may have come back on another connection
                let asked = self.waiting.iter().find(|w| w.asked == job.client && Some(&w.req) == job.req.as_ref()).map_or(job.client, |w| w.answer);
                self.new_password(asked, name, n, h, &mut fx, &mut out)
            }
            (JobOp::NewPassword(NewPassword { old: Some(_), from, .. }), Done::Because(code, why)) => {
                self.pairing.knew_old(&from); // it is the new one that will not do
                vec![self.refused(job.client, code, name, why)]
            }
            (_, Done::Refused(code)) => refused(code),
            (_, Done::Because(code, why)) => vec![self.refused(job.client, code, name, why)],
            (JobOp::Length { clip, then }, Done::Tracks(_)) if self.core.media.contains_key(&clip) => {
                let was = self.core.coming.clone();
                match self.core.apply(&then, now) {
                    Ok((r, f)) => {
                        self.started_by(job.client, &then, was, &f.audio);
                        fx = f;
                        reply_lines(name, r)
                    }
                    Err(code) => refused(code),
                }
            }
            (JobOp::Length { .. }, _) => refused(404),
            (JobOp::Waveform(clip, part), Done::Peaks(p)) => {
                let mut v = json!({"clip": clip, "peaks": p});
                if let Some((from, to)) = part {
                    (v["seek"], v["length"]) = (from.into(), (to - from).into());
                }
                vec![format!("201 {name} OK"), v.to_string()]
            }
            (JobOp::Thumbnail(_), Done::Picture(p)) => vec![format!("201 {name} OK"), p],
            (JobOp::Login(_), Done::Url(u)) => vec![format!("201 {name} OK"), u],
            (JobOp::Link(_), Done::Tracks(ts)) => {
                let list: Vec<Value> = ts.iter().map(|t| track_json(&t.uri, Some(&t.title), Some(&t.artist), t.ms, t.art.as_deref())).collect();
                vec![format!("201 {name} OK"), Value::Array(list).to_string()]
            }
            (JobOp::Find(want), Done::Found(found)) => {
                self.found = found.iter().map(|f| (f.track.uri.clone(), f.track.ms)).collect();
                let list: Vec<Value> = found
                    .iter()
                    .map(|f| {
                        let t = &f.track;
                        let mut v = track_json(&t.uri, Some(&t.title), Some(&t.artist), t.ms, t.art.as_deref());
                        v["by"] = if f.isrc { "isrc" } else { "name" }.into();
                        v["longer"] = (t.ms as i64 - want.ms as i64).into();
                        v
                    })
                    .collect();
                vec![format!("201 {name} OK"), Value::Array(list).to_string()]
            }
            (JobOp::Network(_) | JobOp::PlayLog(..), Done::Json(v)) => vec![format!("201 {name} OK"), v.to_string()],
            (JobOp::Code(..) | JobOp::Logout | JobOp::App(_) | JobOp::Keep(..) | JobOp::Module, Done::Ok)
            | (JobOp::Network(_) | JobOp::Update(_) | JobOp::OutputLevel(_), Done::Ok) => vec![format!("202 {name} OK")],
            _ => refused(500),
        };
        let waited = self.waiting.iter().position(|w| w.asked == job.client && Some(&w.req) == job.req.as_ref());
        let waited = waited.map(|i| self.waiting.swap_remove(i));
        let answer = waited.as_ref().map_or(job.client, |w| w.answer);
        if let (Some(w), false) = (waited, reply.is_empty()) {
            reply[0] = format!("RES {} {}", w.req, reply[0]);
            // A picture is large, and asking for it again does no harm: not kept for a resend. Nor is anything for a
            // connection without a name that is gone: it cannot come back.
            if !picture && (w.key.starts_with('@') || self.clients.contains_key(&answer)) {
                self.replies.entry(w.key).or_default().insert(w.req, (reply.clone(), now));
            }
        }
        if self.clients.contains_key(&answer) {
            out.lines.extend(reply.into_iter().map(|l| (answer, l)));
        }
        self.send(fx, &mut out);
        out
    }

    /// The audio engine could not play the song in `lane` (a missing file, one it cannot decode): it ends
    /// `FAILED` and the next song is cued; an AUTO lane starts it (and warns after a whole round of failures).
    pub fn failed(&mut self, lane: Addr, now: u64) -> Out {
        let mut out = self.tick(now);
        self.ask(|a| a == lane, true, &mut out);
        let fx = self.core.failed(lane, now);
        self.send(fx, &mut out);
        out
    }

    /// The Spotify song that a press waits for sounds, or cannot be played (#418).
    pub fn sounds(&mut self, lane: Addr, clip: &str, now: u64) -> Out {
        let mut out = self.tick(now);
        let (volunteer, told) = (self.coming_is_a_volunteers, out.audio.len());
        let fx = self.core.sounds(lane, clip, now);
        self.send(fx, &mut out);
        let comes = |a: &Audio| matches!(a, Audio::Start { lane: l, .. } | Audio::Resume { lane: l, .. } if *l == lane);
        if out.audio[told..].iter().any(comes) {
            self.mark(lane, volunteer);
        }
        out
    }

    pub fn no_sound_of(&mut self, lane: Addr, clip: &str, now: u64) -> Out {
        let mut out = self.tick(now);
        let fx = self.core.no_sound_of(lane, clip, now);
        self.send(fx, &mut out);
        out
    }

    /// As [`Hub::failed`], for lane `lane`'s `take`-th song: a report about an earlier one is dropped.
    pub fn failed_take(&mut self, lane: Addr, take: u64, now: u64) -> Out {
        if self.takes.get(&lane) == Some(&take) { self.failed(lane, now) } else { self.tick(now) }
    }

    /// As [`Hub::failed_take`], when the disk that the song is on does not answer (#638).
    pub fn stalled_take(&mut self, lane: Addr, take: u64, now: u64) -> Out {
        let mut out = self.tick(now);
        if self.takes.get(&lane) == Some(&take) {
            self.ask(|a| a == lane, true, &mut out);
            let fx = self.core.stalled(lane, now);
            self.send(fx, &mut out);
        }
        out
    }

    /// The song of start `take` waits for its disk.
    pub fn waits_take(&mut self, lane: Addr, take: u64, now: u64) -> Out {
        if self.takes.get(&lane) == Some(&take) {
            self.core.waits_for_disk(lane);
        }
        self.tick(now)
    }

    /// Audio instructions out, each lane's starts counted (see [`Hub::position`]).
    fn audio(&mut self, audio: Vec<Audio>, out: &mut Out) {
        for a in &audio {
            if let Audio::Start { lane, .. } | Audio::Match { lane, .. } = a {
                *self.takes.entry(*lane).or_default() += 1;
            }
        }
        out.audio.extend(audio);
    }

    /// The sound edge says where the song it started as lane `lane`'s `take`-th is: `ms` from the samples played,
    /// and the file's real length when it knows it. A report about an earlier song in the lane is dropped.
    pub fn position(&mut self, lane: Addr, take: u64, ms: u64, length: Option<u64>, now: u64) -> Out {
        if self.takes.get(&lane) == Some(&take) {
            self.core.heard(lane, ms, length, now);
            // it has sounded for so long now
            if let Some((_, at, from)) = self.pressed.get(&lane).copied().filter(|(t, _, from)| *t == take && ms > *from) {
                self.pressed.remove(&lane);
                self.health.pressed(now.saturating_sub(ms - from).saturating_sub(at));
            }
        }
        self.tick(now)
    }

    /// What a channel sounds like now, to the screens that draw it. Not the headphones: the screens draw what the arena hears.
    pub fn spectrum(&mut self, channel: u32, h: crate::words::Hearing) -> Out {
        let mut out = Out::default();
        if channel == line::PFL {
            return out;
        }
        // to a tenth: LUFS and dBFS
        let tenth = |v: Option<f32>| v.map(|v| (v as f64 * 10.0).round() / 10.0);
        let body = json!({"channel": channel, "bands": h.bands, "lufs": tenth(h.lufs), "peak": tenth(h.peak)}).as_object().expect("object").clone();
        self.broadcast(&Event { name: "SPECTRUM", topic: Topic::Spectrum, body }, false, &mut out);
        out
    }

    /// What the computer says of itself, once in [`health::STEP`] (#737): to the devices that ask for `HEALTH`.
    pub fn vitals(&mut self, v: &Vitals, now: u64) -> Out {
        let mut out = self.tick(now);
        let mut devices: Vec<Value> = Vec::new();
        for (id, c) in &self.clients {
            let Some(name) = c.name.as_deref().filter(|_| c.role.is_some()) else { continue };
            let r = v.reached.iter().find(|(i, _)| i == id).map(|(_, r)| r.clone()).unwrap_or_default();
            devices.push(json!({"name": name, "by": r.by, "signal": r.signal, "delay": r.delay.map(|d| (d as f64 * 10.0).round() / 10.0)}));
        }
        devices.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        let follows = self.game.polling() && !self.game.time.final_;
        let seen = health::Seen { core: &self.core, network: &self.network, site: follows.then(|| self.game.source.word()), devices };
        self.health.step(v, seen, now);
        self.tell_health(true, &mut out);
        out
    }

    /// Whoever has asked since the last time gets all there is; after a `step` the others get what is new.
    fn tell_health(&mut self, step: bool, out: &mut Out) {
        if !self.health.begun() {
            return;
        }
        let news = step.then(|| self.health.news());
        for (id, c) in self.clients.iter_mut().filter(|(_, c)| c.topics.contains(&Topic::Health)) {
            let what = if !std::mem::replace(&mut c.healthy, true) {
                self.health.whole()
            } else if let Some(n) = &news {
                n.clone()
            } else {
                continue;
            };
            c.seq += 1;
            let mut body = Map::new();
            body.insert("seq".into(), c.seq.into());
            body.extend(what);
            out.lines.push((*id, "101 HEALTH".into()));
            out.lines.push((*id, Value::Object(body).to_string()));
        }
    }

    /// The sound of lane `lane`'s `take`-th song ran out: it finished (see [`Core::ended`]).
    pub fn ended(&mut self, lane: Addr, take: u64, now: u64) -> Out {
        let mut out = self.tick(now);
        if self.takes.get(&lane) == Some(&take) {
            self.ask(|a| a == lane, false, &mut out);
            let fx = self.core.ended(lane, now);
            self.send(fx, &mut out);
        }
        out
    }

    /// The sound edge started the next song of lane `lane` by itself, as told ahead (see [`Core::switched`]).
    pub fn switched(&mut self, lane: Addr, take: u64, now: u64) -> Out {
        let mut out = Out::default();
        if self.takes.get(&lane) == Some(&take) {
            self.at = now;
            let fx = self.core.switched(lane, now);
            self.send(fx, &mut out);
        }
        out
    }

    /// The sound edge cannot start the next song of lane `lane` by itself.
    pub fn no_ahead(&mut self, lane: Addr, take: u64, now: u64) -> Out {
        if self.takes.get(&lane) == Some(&take) {
            self.core.no_ahead(lane);
        }
        self.tick(now)
    }

    /// The media scanner saw the folder change (see [`Core::media_changed`]).
    pub fn media(&mut self, change: &MediaChange, now: u64) -> Out {
        let mut out = self.tick(now);
        let stick = change.removed.iter().any(|c| c.starts_with(crate::core::STICKS));
        let fx = if stick { self.core.stick_out(change, now) } else { self.core.media_changed(change) };
        self.renamed(change, &mut out);
        self.send(fx, &mut out);
        out
    }

    /// The songs that the automation names follow their files too.
    fn renamed(&mut self, change: &MediaChange, out: &mut Out) {
        if !change.renamed.is_empty() && !self.automation.is_empty() {
            self.with_automation(out, |a, h, now, at| a.renamed(&change.renamed, h, now, at));
        }
    }

    /// The media folder is being read for the first time: so many files, and of how many (`READING`, on STATE).
    pub fn reading(&mut self, n: usize, of: usize, now: u64) -> Out {
        let mut out = self.tick(now);
        if self.core.reading.is_some_and(|r| r != (n, of)) {
            self.core.reading = Some((n, of));
            let mut fx = Fx::default();
            fx.ev("READING", json!({"read": n, "of": of}));
            self.send(fx, &mut out);
        }
        out
    }

    /// The media folder is read (`READING` with null, then `MEDIA` and the lanes it changed).
    pub fn media_read(&mut self, change: &MediaChange, now: u64) -> Out {
        let mut out = self.tick(now);
        let fx = self.core.media_read(change);
        self.renamed(change, &mut out);
        self.send(fx, &mut out);
        out
    }

    /// How many files have their loudness measured, and of how many (`LOUDNESS`, on STATE).
    pub fn measured(&mut self, n: usize, of: usize, now: u64) -> Out {
        let mut out = self.tick(now);
        if self.core.measured != Some((n, of)) {
            self.core.measured = Some((n, of));
            let mut fx = Fx::default();
            fx.ev("LOUDNESS", json!({"measured": n, "of": of}));
            self.send(fx, &mut out);
        }
        out
    }

    /// A file's tempo is measured (`TEMPO`, on STATE): the screens' song lists can be told it without reading them again.
    pub fn tempo(&mut self, clip: &str, tempo: u32, now: u64) -> Out {
        let mut out = self.tick(now);
        if let Some(i) = self.core.media.get_mut(clip).filter(|i| i.tempo != Some(tempo)) {
            i.tempo = Some(tempo);
            let mut fx = Fx::default();
            fx.ev("TEMPO", json!({"clip": clip, "tempo": tempo}));
            self.send(fx, &mut out);
        }
        out
    }

    /// Where a file's beats are is measured (#220). No screen is told; one that wants to know asks (`MEDIA BEATS`).
    pub fn beats(&mut self, clip: &str, beats: Arc<Grid>) {
        if let Some(i) = self.core.media.get_mut(clip) {
            i.beats = Some(beats);
        }
    }

    /// The channel's first sound output changed (see [`Hub::output_of`]).
    pub fn output(&mut self, channel: u32, state: &str, error: Option<String>, now: u64) -> Out {
        self.output_of(channel, 1, state, error.map(Message::from), None, now)
    }

    /// Output `n` (from 1) of a channel changed; `name` is the device's description when the edge found it. When
    /// the channel had no output left and one is back, the audio engine is told again what should sound.
    pub fn output_of(&mut self, channel: u32, n: usize, state: &str, error: Option<Message>, name: Option<&str>, now: u64) -> Out {
        let mut out = self.tick(now);
        let was = self.core.output_up(channel);
        // A desk that leaves takes its own output with it: nothing is wrong with the arena's.
        let of =
            |h: &Hub| h.core.channels.get(&channel).and_then(|c| c.outputs.get(n.checked_sub(1)?)).filter(|o| !o.network).map(|o| o.state.clone());
        let before = of(self);
        let fx = self.core.set_output(channel, n, state, error, name, now);
        self.send(fx, &mut out);
        if state == "lost" && before.as_deref() == Some("ok") {
            // the channel's name, or else the sound card's
            let name = self.core.channels.get(&channel).and_then(|c| c.name.clone().or_else(|| c.outputs.get(n - 1).map(|o| o.name.clone())));
            let name = name.unwrap_or_default();
            out.notices.push(msg!("notice.output", name = name));
        }
        if before.as_deref() == Some("ok") || state == "ok" {
            let name = self.core.channels.get(&channel).and_then(|c| c.outputs.get(n.checked_sub(1)?)).filter(|o| !o.network).map(|o| o.name.clone());
            if let Some(name) = name {
                self.health.mark("output", Some(&name), state != "ok" && state != "off", now);
            }
        }
        if !was && self.core.output_up(channel) {
            // Told before it was back: that lane has no voice to go on with, and is started now (#378).
            out.audio.retain(|a| !matches!(a, Audio::Resume { lane, .. } if lane.channel == channel));
            let replay = self.core.replay(channel, now);
            self.audio(replay, &mut out);
        }
        out
    }

    /// An output's sound had gaps (#279).
    pub fn dropouts(&mut self, channel: u32, n: usize, more: u32) -> Out {
        let mut out = Out::default();
        self.health.dropouts(more);
        let fx = self.core.dropouts(channel, n, more);
        self.send(fx, &mut out);
        out
    }

    /// A desk asks to talk to the arena (#158). Err: who talks already, or nobody when there is no such channel.
    pub fn talk_start(&mut self, who: &str, channel: Option<u32>, duck: f64, now: u64) -> (Out, Result<(), Option<String>>) {
        let mut out = self.tick(now);
        let r = self.core.talk_start(who, channel, duck).map(|fx| self.send(fx, &mut out));
        (out, r)
    }

    /// It no longer talks, or cannot.
    pub fn talk_end(&mut self, who: &str, now: u64) -> Out {
        let mut out = self.tick(now);
        let fx = self.core.talk_end(who);
        self.send(fx, &mut out);
        out
    }

    /// Somebody set the computer's clock, as when a box without a battery clock comes to a network: what is kept by the wall
    /// clock goes with it, so that it is as long ago as it was (#585).
    fn watch_clock(&mut self, now: u64) -> bool {
        /// A clock that is only trimmed goes a little fast or slow.
        const SET: u64 = 2_000;
        let is = (self.clock)(now);
        let ahead = is.ms as i64 - is.up as i64;
        let by = ahead - *self.ahead.get_or_insert(ahead);
        if by.unsigned_abs() < SET {
            return false;
        }
        eprintln!("the computer's clock was set {} s {}: it is {}", by.unsigned_abs() / 1000, if by > 0 { "forward" } else { "back" }, is.text);
        self.ahead = Some(ahead);
        self.clock_set = true;
        // one that is long ago stays there, or is of the right time and was only read with a wrong one
        let was = is.ms.saturating_add_signed(-by);
        self.game_moved = self.game_moved.map(|at| if was.abs_diff(at) < BREAK { at.saturating_add_signed(by) } else { at });
        if let Some((_, wall)) = &mut self.going {
            *wall = wall.saturating_add_signed(by);
        }
        self.plays.clock_set(by);
        true
    }

    /// Time passes: songs that end, `TIME` once a second, and replies too old to keep.
    pub fn tick(&mut self, now: u64) -> Out {
        let mut out = Out::default();
        self.at = now;
        if let Some(n) = self.refused.more(now) {
            eprintln!("pairing refused {n} more times in the last minute");
        }
        if self.watch_clock(now) {
            // at once: the engine may be killed before a screen says anything
            self.persist(&mut out);
        }
        self.ask(|_| false, false, &mut out);
        let fx = self.core.tick(now);
        self.send(fx, &mut out);
        self.watch_login(now, &mut out);
        self.lend(now, &mut out);
        // the clock by hand goes on (#414)
        match self.game.run(now) {
            crate::game::Ran::No => {}
            crate::game::Ran::On => self.see_game(false),
            crate::game::Ran::Over(e) => self.send(Fx { events: vec![e], ..Fx::default() }, &mut out),
        }
        let t = &self.game.time;
        if self.game_clock.as_ref().is_none_or(|(p, c)| (*p, c) != (t.period, &t.clock)) {
            // what there was at the start is not a move
            if self.game_clock.replace((t.period, t.clock.clone())).is_some() {
                self.game_moved = Some((self.clock)(now).ms);
            }
        }
        while let Some(w) = self.store.take_warning() {
            self.warn_into(msg!("save.failed", why = w), &mut out);
        }
        if now / 1000 > self.last_time / 1000 {
            for (a, pos) in self.core.running(now) {
                if self.core.at(a).and_then(|l| l.fg.as_ref()).is_some_and(|f| f.waits(now) > 0) {
                    continue; // a screen would let it go on from now
                }
                let e = Event {
                    name: "TIME",
                    topic: Topic::Time,
                    body: json!({"layer": a.to_string(), "position": pos}).as_object().expect("object").clone(),
                };
                self.broadcast(&e, false, &mut out);
            }
        }
        if now / 1000 > self.last_time / 1000 && !self.automation.is_empty() {
            let minute = (self.clock)(now).text.get(11..16).unwrap_or_default().to_string();
            let was = std::mem::replace(&mut self.minute, minute.clone());
            if self.clock_set {
                self.happen("time", json!({"time": minute, "set": true}));
            } else if !was.is_empty() && was != minute {
                self.happen("time", json!({"time": minute}));
            }
        }
        if now / 1000 > self.last_time / 1000 {
            self.clock_set = false;
        }
        self.automate(&mut out);
        self.tell_alerts(&mut out);
        self.last_time = now;
        if !self.volunteers.is_empty() {
            let core = &self.core;
            self.volunteers.retain(|a| core.busy(*a));
        }
        for m in self.replies.values_mut() {
            m.retain(|_, (_, at)| now.saturating_sub(*at) < REMEMBER_MS);
        }
        self.lately.forget_old(now);
        out
    }
}

/// Whether a screen may send this command, or the role it takes ([`Command::needs`]). A paired screen may always forget itself.
fn may(c: &Client, cmd: &Command) -> Result<(), Role> {
    match cmd.needs() {
        Some(_) if matches!(cmd, Command::Unpair(n) if c.screen.as_deref() == Some(n)) => Ok(()),
        Some(needs) if c.role.is_none_or(|r| r < needs) => Err(needs),
        _ => Ok(()),
    }
}

/// What `access` says to a screen from before the roles.
fn access(role: Option<Role>) -> &'static str {
    match role {
        None => "none",
        Some(Role::Viewer) => "readonly",
        Some(_) => "full",
    }
}

/// What the log has, with who asked for it, of the commands that change the box.
fn of_the_box(cmd: &Command) -> Option<&'static str> {
    Some(match cmd {
        Command::Network(NetworkOp::Own(..) | NetworkOp::Join(..)) => "the network is to be changed",
        Command::Update(UpdateOp::Install) => "the update is to be installed",
        Command::Venue(VenueOp::Import(_) | VenueOp::Use(_) | VenueOp::Remove(_)) => "the venues are to be changed",
        _ => return None,
    })
}

fn needs_role(role: Role) -> Message {
    match role {
        Role::Admin => msg!("refused.role.admin"),
        Role::Dj => msg!("refused.role.dj"),
        Role::Volunteer | Role::Viewer => msg!("refused.role.volunteer"),
    }
}

fn key_of(name: &str, trusted: bool) -> String {
    format!("{}{name}", if trusted { '!' } else { '@' })
}

fn unpaired(screen: &str, why: &str) -> Event {
    let body = Map::from_iter([("name".to_string(), json!(screen)), ("why".to_string(), json!(why))]);
    Event { name: "UNPAIRED", topic: Topic::State, body }
}

/// The Spotify clip a command would cue or start, if any.
fn new_spotify_clip(cmd: &Command) -> Option<&str> {
    let clip = match cmd {
        Command::LoadBg { clip, .. } | Command::PlanLoad { clip, .. } | Command::Play { clip: Some(clip), .. } | Command::Listen { clip, .. } => clip,
        _ => return None,
    };
    is_spotify(clip).then_some(clip.as_str())
}

/// An alert for the screens: `left` in ms when it is counted down.
fn alert_as_of((_, ends, counts, mut v): (String, u64, bool, Value), now: u64) -> Value {
    if counts {
        v["left"] = ends.saturating_sub(now).into();
    }
    v
}

fn reply_lines(name: &str, reply: Reply) -> Vec<String> {
    match reply {
        Reply::Ok => vec![format!("202 {name} OK")],
        Reply::One(l) => vec![format!("201 {name} OK"), l],
        Reply::List(items) => {
            let mut v = vec![format!("200 {name} OK")];
            v.extend(items);
            v.push(String::new());
            v
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::automation::Automation;
    use crate::core::ClipInfo;
    use crate::game::{Adapters, OVR};

    fn hub() -> (Hub, Id) {
        let mut core = crate::script::standard();
        core.media.insert("goals/a".into(), ClipInfo { length: 100_000, title: None, artist: None, art: None, ..Default::default() });
        let mut h = Hub::new(core, Automation::boxed());
        let id = h.connect();
        h.line(id, "SUBSCRIBE STATE", 0);
        (h, id)
    }
    fn lines(out: &Out) -> Vec<&str> {
        out.lines.iter().map(|(_, l)| l.as_str()).collect()
    }

    /// #378: the song that covered it ended while there was no output; that is found out as the output comes back. Requirements: RP-42.
    #[test]
    fn a_lane_that_comes_back_with_the_output_is_started_once() {
        let (mut h, id) = hub();
        for l in ["LANE SET 1-20 RESUME ON", "PLAY 1-20 goals/a", "PLAY 1-60 goals/a"] {
            h.line(id, l, 0);
        }
        let end = h.core.channels[&1].lanes[&60].fg.as_ref().unwrap().length;
        let out = h.output(1, "ok", None, end + 10);
        let lane = Addr { channel: 1, layer: Some(20) };
        let told: Vec<&Audio> = out.audio.iter().filter(|a| matches!(a, Audio::Start { .. } | Audio::Resume { .. })).collect();
        assert!(matches!(told[..], [Audio::Start { lane: l, .. }] if l == &lane), "{:?}", out.audio);
    }

    /// Requirements: RP-111.
    #[test]
    fn a_measured_tempo_is_told_once_and_the_files_are_listed_with_what_is_known() {
        let mut core = Core::new();
        let info = ClipInfo { length: 100_000, title: Some("A goal".into()), style: Some("Rock".into()), added: 1_700_000_000, ..Default::default() };
        core.media.insert("goals/a".into(), info);
        core.media.insert("goals/b".into(), ClipInfo { length: 5_000, ..Default::default() });
        let mut hub = Hub::new(core, Automation::boxed());
        let id = hub.connect();
        hub.line(id, "SUBSCRIBE STATE", 0);
        let told = |o: Out| lines(&o).iter().any(|l| l.contains("TEMPO"));
        assert!(told(hub.tempo("goals/a", 142, 0)));
        assert!(!told(hub.tempo("goals/a", 142, 0)), "no news");
        assert!(!told(hub.tempo("goals/gone", 142, 0)));
        hub.beats("goals/a", Arc::new(Grid { beats: vec![120, 620, 1121], every: 4, first: 0 }));
        assert_eq!(lines(&hub.line(id, "MEDIA BEATS goals/a", 0)), ["201 MEDIA OK", r#"{"clip":"goals/a","beats":[120,620,1121]}"#]);
        assert!(lines(&hub.line(id, "MEDIA BEATS goals/none", 0))[0].starts_with("404 MEDIA"));
        let out = hub.line(id, "MEDIA LIST", 0);
        assert_eq!(
            lines(&out),
            [
                "200 MEDIA OK",
                r#"{"clip":"goals/a","title":"A goal","artist":null,"length":100000,"style":"Rock","tempo":142,"added":1700000000}"#,
                r#"{"clip":"goals/b","title":"b","artist":null,"length":5000}"#,
                ""
            ]
        );
    }

    /// Requirements: RP-172.
    #[test]
    fn a_skip_in_a_covered_song_is_refused_because_it_is_covered() {
        let (mut h, id) = hub();
        for l in [r#"LANE ADD 1-120 "Break" RESUME ON"#, r#"LANE ADD 1-160 "Goal""#, "PLAY 1-120 goals/a", "PLAY 1-160 goals/a"] {
            assert!(lines(&h.line(id, l, 0))[0].starts_with("202"), "{l}");
        }
        assert_eq!(lines(&h.line(id, "CALL 1-120 SEEK 5000", 0))[0], "403 CALL ERROR another lane covers Break: stop that one first");
        h.line(id, "STOP 1-160", 0);
        assert!(lines(&h.line(id, "CALL 1-120 SEEK 5000", 0))[0].starts_with("202"));
        assert_eq!(lines(&h.line(id, "CALL 1-120 SEEK 100000", 0))[0], "403 CALL ERROR that is past the end of the song, which is 1:40.0 long");
    }

    /// Requirements: RP-172.
    #[test]
    fn a_refusal_says_why() {
        let (mut h, id) = hub();
        for l in [r#"LANE ADD 1-120 "Loop""#, r#"LANE ADD 1-130 "Empty""#, r#"LANE ADD 1-140 "Taken""#, "PLAY 1-120 goals/a", r#"SESSION SAVE "s""#] {
            h.line(id, l, 0);
        }
        let long = format!("LANE SET 1-130 NAME {}", "x".repeat(61));
        let cases = [
            ("PLAY 1-130", "404 PLAY ERROR Empty has no song to play"),
            ("PLAY 1-130 nothing", "404 PLAY ERROR nothing is not in the music folder"),
            ("PLAY 1-99", "401 PLAY ERROR there is no lane 1-99"),
            ("PAUSE 1-130", "403 PAUSE ERROR nothing plays on Empty"),
            ("RESUME 1-130", "403 RESUME ERROR nothing plays on Empty"),
            ("CALL 1-130 SEEK 5", "403 CALL ERROR nothing plays on Empty"),
            ("CALL 1-120 SEEK 100000", "403 CALL ERROR that is past the end of the song, which is 1:40.0 long"),
            ("PLAY 1-120 THEN", "403 PLAY ERROR Loop is not set to hand over to another lane"),
            ("PLAY 1-120 THEN 1-130 MIX 100", "404 PLAY ERROR Loop has nothing to go over to: Empty has no song to play"),
            ("PLAY 1-120 THEN 1-120 MIX 100", "403 PLAY ERROR a lane cannot hand over to itself, or start with itself"),
            ("LANE SET 1-120 THEN 1-120 MIX 100", "403 LANE ERROR a lane cannot hand over to itself, or start with itself"),
            ("LANE SET 1-120 MIX 60001", "403 LANE ERROR MIX goes from 0 to 60000"),
            ("LANE SET 1-120 THEN 1-130 MIX 60001", "403 LANE ERROR MIX goes from 0 to 60000"),
            ("LANE ADD 1-150 x MIX 60001", "403 LANE ERROR MIX goes from 0 to 60000"),
            ("MATCH SET SCORE 1 1000", "403 MATCH ERROR SCORE goes from 0 to 999"),
            ("MATCH SET HOME 1000", "403 MATCH ERROR HOME goes from 0 to 999"),
            ("MATCH SET AWAY x", "403 MATCH ERROR AWAY goes from 0 to 999"),
            ("MATCH SET PERIOD 100 CLOCK 5:00", "403 MATCH ERROR PERIOD goes from 0 to 99"),
            ("MATCH SET PERIOD 2 CLOCK 5:60", "403 MATCH ERROR the clock is minutes and seconds, like 12:34"),
            ("PLAY 1-120 THEN 1-130 MIX 60001", "403 PLAY ERROR MIX goes from 0 to 60000"),
            ("LANE REMOVE 1-120", "403 LANE ERROR Loop is playing, paused or covered: stop it first"),
            ("LANE MOVE 1-120 1-125", "403 LANE ERROR Loop is playing, paused or covered: stop it first"),
            ("LANE MOVE 1-130 1-140", "403 LANE ERROR there is a lane at 1-140 already"),
            ("LANE MOVE 1-130 1-0", "403 LANE ERROR a lane cannot be at 1-0"),
            (r#"LANE ADD 1-130 "x""#, "403 LANE ERROR there is a lane at 1-130 already"),
            (&long, "403 LANE ERROR a name has 1 to 60 characters"),
            (r#"LANE SET 1-130 NAME """#, "403 LANE ERROR a name has 1 to 60 characters"),
            ("LANE SET 1-130 NAME \u{feff}", "403 LANE ERROR a name has 1 to 60 characters"),
            ("LANE SET 1-130 COLOR red", "403 LANE ERROR red is not a colour: write one like #ff8800"),
            ("LANE SET 1-130 ICON nix", "403 LANE ERROR that is not an icon Engine knows"),
            (r#"SESSION LOAD "s""#, "403 SESSION ERROR stop the music first: Loop is playing, paused or covered"),
            ("SESSION RESTART", "403 SESSION ERROR stop the music first: Loop is playing, paused or covered"),
            (r#"SESSION SAVE "--""#, "403 SESSION ERROR a session's name has 1 to 60 characters, with a letter or a digit"),
            ("CLEAR 1-130 9", "403 CLEAR ERROR Empty has no song number 9: it has 0"),
            ("MOVE 1-130 9 1", "403 MOVE ERROR Empty has no song number 9: it has 0"),
            ("CUE 1-130 9", "403 CUE ERROR Empty has no song number 9: it has 0"),
            ("LOADBG 1-130 goals/a PLAN 5", "403 LOADBG ERROR Empty has no song number 5: it has 0"),
            ("START 1-130 goals/a 999999", "403 START ERROR that is past the end of the song, which is 1:40.0 long"),
            ("ENDPOINT 1-130 goals/a 0", "403 ENDPOINT ERROR the in point must come before the out point"),
            ("POINTS goals/a IN 1500 OUT 100", "403 POINTS ERROR the in point must come before the out point"),
            ("GAIN goals/a 11", "403 GAIN ERROR GAIN goes from -20 to 10"),
            ("LEVELS goals/a 999999 1", "403 LEVELS ERROR that is past the end of the song, which is 1:40.0 long"),
            ("MIXER 1-130 VOLUME 3", "403 MIXER ERROR VOLUME goes from 0 to 2"),
            ("MIXER MASTER VOLUME 3", "403 MIXER ERROR VOLUME goes from 0 to 1"),
            ("MIXER 1 LOUDNESS -7", "403 MIXER ERROR LOUDNESS goes from -30 to -8"),
            ("MIXER 1 TEST", "403 MIXER ERROR stop the music first: the test tone is never played over a song"),
            ("MATCH SET CLOCK 12:99", "403 MATCH ERROR the clock is minutes and seconds, like 12:34"),
            (r#"MATCH FORMAT USE "nix""#, "404 MATCH ERROR there is no game format called nix"),
            ("MATCH GAME x y", "403 MATCH ERROR a game is chosen by its number at the league"),
            ("STREAMING SPOTIFY LOGIN", "503 STREAMING FAILED Spotify is not set up in Engine"),
            ("STREAMING LINK http://x", "403 STREAMING ERROR that is not a link to a Spotify track, album or playlist"),
            ("PAIR 000000 x", "403 PAIR ERROR the PIN is not right"),
            ("LOCK 1", "501 LOCK FAILED Engine cannot do that"),
            ("VENUE USE nix", "404 VENUE ERROR there is no list from a venue called nix"),
            ("NETWORK", "501 NETWORK FAILED Engine does not run on a portable kit, so the network is not changed here"),
            ("UPDATE", "501 UPDATE FAILED Engine does not run on a portable kit, so it is not updated from here"),
            ("OUTPUTLEVEL MIC", "501 OUTPUTLEVEL FAILED Engine does not run on a portable kit, so the output level is the computer's own volume"),
            ("HELLO 9 x", "403 HELLO ERROR Engine speaks version 0.1 of the protocol"),
        ];
        let mut wrong = Vec::new();
        for (line, want) in cases {
            let got = h.line(id, line, 0).lines.first().map(|l| l.1.clone()).unwrap_or_default();
            if got != want {
                wrong.push(format!("{line}: {got}"));
            }
        }
        h.line(id, "STOP 1-120", 0);
        h.line(id, "SESSION NEW", 0);
        for (line, want) in [
            ("SESSION SAVE", "402 SESSION ERROR the session has no name yet: save it under one first"),
            (r#"SESSION SAVE "s""#, "403 SESSION ERROR there is a session called s already"),
            (r#"SESSION LOAD "nix""#, "404 SESSION ERROR there is no session called nix"),
            (r#"SESSION DELETE "nix""#, "404 SESSION ERROR there is no session called nix"),
        ] {
            let got = h.line(id, line, 0).lines.first().map(|l| l.1.clone()).unwrap_or_default();
            if got != want {
                wrong.push(format!("{line}: {got}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
        h.line(id, "MESSAGES IDS", 0);
        let said = h.line(id, "PLAY 1-130", 0).lines[0].1.clone();
        let why: Value = serde_json::from_str(said.strip_prefix("404 PLAY ERROR ").unwrap()).unwrap();
        assert_eq!((&why["id"], &why["values"]["lane"]), (&json!("refused.lane_empty"), &json!("Empty")));
    }

    /// Requirements: RP-172.
    #[test]
    fn a_refusal_keeps_its_tag_its_line_and_what_was() {
        let (mut h, id) = hub();
        let mut first = |l: &str| h.line(id, l, 0).lines.into_iter().map(|l| l.1).collect::<Vec<_>>();
        // an open quote (#362)
        assert_eq!(first(r#"REQ 1 SESSION SAVE "Final 3"#)[0], "RES 1 400 ERROR");
        let cut = first(r#"REQ 2 GAMETYPE LOAD {"format":"rinkdj-game-type","name":"cut of"#);
        assert!(cut[0].starts_with("RES 2 403 GAMETYPE ERROR ") && cut.len() == 1, "{cut:?}");
        // a break in what is said back (#363)
        assert_eq!(first("REQ 3 PING \"a\r\\n101 LANE\"").len(), 2);
        for l in ["REQ 4 AUTOMATION SCRIPT \"a\r\\n101 LANE\"", "REQ 5 PLAY 1-60 \"a\r\\n101 LANE\""] {
            let got = first(l);
            assert!(got.len() == 1 && !got[0].contains(char::is_control), "{got:?}");
        }
        first("LANE SET 1-60 NAME \"Home\r\\n goal\u{feff}\"");
        assert!(first("LANE LIST 1").iter().any(|l| l.starts_with("1-60 \"Home   goal\"")), "a name has no breaks");
        // a start point (#364)
        assert!(first("LOADBG 1-60 goals/a SEEK 256 PLAN 5")[0].starts_with("403 LOADBG ERROR "));
        assert_eq!(first("START 1-60 goals/a")[1], "0");
        // a name no session can have (#369)
        for op in ["LOAD", "DELETE"] {
            let got = first(&format!("SESSION {op} {}", "x".repeat(300)));
            assert!(got.len() == 1 && got[0].starts_with("404 SESSION ERROR ") && got[0].chars().count() < 120, "{got:?}");
        }
    }

    /// Requirements: RP-17.
    #[test]
    fn the_audio_reports_a_song_and_a_report_about_an_earlier_one_is_dropped() {
        let (mut h, _) = hub();
        h.core.audio_timing = true;
        let lane = Addr { channel: 1, layer: Some(60) };
        h.line(1, "PLAY 1-60 goals/a", 0);
        h.position(lane, 1, 1_000, Some(103_000), 1_500);
        assert_eq!(h.core.running(2_000), [(lane, 1_500)], "where the audio is, not the clock");
        // The song is played again: a late report about take 1 changes nothing.
        h.line(1, "STOP 1-60", 3_000);
        h.line(1, "PLAY 1-60 goals/a", 3_000);
        h.position(lane, 1, 90_000, None, 3_100);
        assert!(h.ended(lane, 1, 3_100).lines.is_empty());
        assert_eq!(h.core.running(3_100), [(lane, 100)]);
        h.position(lane, 2, 50, None, 3_100);
        let out = h.ended(lane, 2, 3_200);
        assert_eq!(lines(&out)[0], "101 END");
        assert!(lines(&out)[1].contains(r#""reason":"FINISHED""#));
    }

    /// What follows a `101 HEALTH`, for each that got one.
    fn healths(out: &Out) -> Vec<(Id, Value)> {
        let body = |w: &[(Id, String)]| (w[0].1 == "101 HEALTH").then(|| (w[1].0, serde_json::from_str(&w[1].1).unwrap()));
        out.lines.windows(2).filter_map(body).collect()
    }

    /// Requirements: RP-229.
    #[test]
    fn health_goes_by_name_to_who_has_full_access() {
        let (mut h, id) = hub();
        let v = Vitals { temp: Some(55.0), limits: Some([70.0, 80.0]), ..Vitals::default() };
        h.line(id, "HELLO 0.1 bench", 0);
        h.line(id, "SUBSCRIBE", 0);
        assert!(healths(&h.vitals(&v, 1_000)).is_empty(), "not to one that did not ask by name");
        // all there is at once, after the reply
        let out = h.line(id, "SUBSCRIBE HEALTH", 2_000);
        assert_eq!(lines(&out)[0], "201 SUBSCRIBE OK");
        let first = &healths(&out)[0].1;
        assert_eq!((&first["at"], &first["hour"]["temp"], &first["now"]["is"]), (&json!(1_000), &json!([55.0]), &json!("ok")));
        assert_eq!(first["now"]["devices"], json!([{"name": "bench", "by": null, "signal": null, "delay": null}]));
        // then what is new
        let reached = vec![(id, crate::words::Reached { by: Some("wifi"), signal: Some(-61.0), delay: Some(4.26) })];
        let next = &healths(&h.vitals(&Vitals { reached, ..v.clone() }, 11_000))[0].1;
        assert_eq!((next["point"]["temp"].as_f64(), next.get("hour")), (Some(55.0), None));
        assert_eq!(next["now"]["devices"], json!([{"name": "bench", "by": "wifi", "signal": -61.0, "delay": 4.3}]));
        assert_eq!(next["seq"].as_u64(), first["seq"].as_u64().map(|n| n + 1));
        // that alone ends, and the rest goes on
        assert_eq!(lines(&h.line(id, "UNSUBSCRIBE HEALTH", 12_000))[0], "202 UNSUBSCRIBE OK");
        assert!(healths(&h.vitals(&v, 21_000)).is_empty());
        assert!(lines(&h.line(id, "PLAY 1-60 goals/a", 22_000)).iter().any(|l| l.starts_with("101 ")));
        // asked again: all of it again
        assert_eq!(healths(&h.line(id, "SUBSCRIBE HEALTH", 23_000))[0].1["hour"]["temp"].as_array().unwrap().len(), 3);
        h.line(id, "UNSUBSCRIBE", 24_000);
        assert_eq!(lines(&h.line(id, "STOP 1-60", 24_000)), ["202 STOP OK"]);
        // it names the devices: not for one that has not paired
        let far = h.connect_from(false);
        assert_eq!(lines(&h.line(far, "SUBSCRIBE HEALTH", 25_000)), ["503 SUBSCRIBE FAILED"]);
    }

    /// Requirements: RP-229.
    #[test]
    fn health_has_the_outputs_the_dropouts_and_the_press() {
        let (mut h, id) = hub();
        h.core.audio_timing = true;
        h.line(id, "SUBSCRIBE HEALTH", 0);
        let lane = Addr { channel: 1, layer: Some(60) };
        h.output_of(1, 1, "ok", None, None, 0);
        h.line(id, "PLAY 1-60 goals/a", 1_000);
        // 40 ms of it were heard 130 ms after the press
        h.position(lane, 1, 40, Some(100_000), 1_130);
        h.position(lane, 1, 540, Some(100_000), 1_640);
        h.dropouts(1, 1, 3);
        let told = |out: &Out| healths(out)[0].1.clone();
        let t = told(&h.vitals(&Vitals::default(), 10_000));
        assert_eq!((&t["hour"]["press"], &t["hour"]["dropouts"]), (&json!([90.0]), &json!([3.0])));
        assert_eq!(t["now"]["says"][0]["text_id"], "health.dropouts");
        // the output goes: the arena is silent
        h.output_of(1, 1, "lost", None, None, 12_000);
        let t = told(&h.vitals(&Vitals::default(), 20_000));
        assert_eq!((&t["now"]["is"], &t["now"]["says"][0]["text_id"]), (&json!("bad"), &json!("health.no_sound")));
        assert_eq!((&t["marks"][0]["what"], &t["marks"][0]["at"], &t["marks"][0]["for"]), (&json!("output"), &json!(12_000), &Value::Null));
        h.output_of(1, 1, "ok", None, None, 25_000);
        let t = told(&h.vitals(&Vitals::default(), 30_000));
        assert_eq!((&t["marks"][0]["for"], &t["point"].get("press")), (&json!(13_000), &None));
        // two channels on one sound card: it is said once (#744), and as bad as the worse of the two
        h.output_of(1, 1, "ok", None, Some("Play! 3"), 30_100);
        h.output_of(2, 1, "ok", None, Some("Play! 3"), 30_100);
        h.output_of(2, 1, "lost", None, None, 30_200);
        h.output_of(1, 1, "lost", None, None, 30_200);
        let t = told(&h.vitals(&Vitals::default(), 30_300));
        let of_output: Vec<&Value> = t["now"]["says"].as_array().unwrap().iter().filter(|s| s["do_id"] == "health.output.do").collect();
        assert_eq!((of_output.len(), &of_output[0]["text"]), (1, &json!("No sound: Play! 3 does not answer")));
        h.output_of(1, 1, "ok", None, None, 30_400);
        h.output_of(2, 1, "ok", None, None, 30_400);
        // a new game begins its own list, and the hour stays
        h.line(id, "STOP 1-60", 31_000);
        assert!(lines(&h.line(id, "SESSION RESTART", 31_000))[0].starts_with("202"));
        h.vitals(&Vitals::default(), 40_000);
        let t = told(&h.line(id, "SUBSCRIBE HEALTH", 41_000));
        assert_eq!((t["game"]["dropouts"].as_array().unwrap().len(), t["hour"]["dropouts"].as_array().unwrap().len()), (1, 5));
        assert_eq!(t["game"]["dropouts"], json!([0.0]));
    }

    /// Requirements: RP-97, RP-107, RP-125.
    #[test]
    fn the_spectrum_goes_to_who_asks_for_it() {
        let (mut h, id) = hub();
        h.line(id, "SUBSCRIBE", 0);
        let heard = |lufs, peak| crate::words::Hearing { bands: vec![0, 99], lufs, peak };
        assert!(h.spectrum(1, heard(None, None)).lines.is_empty(), "not to a screen that did not ask by name");
        h.line(id, "SUBSCRIBE SPECTRUM", 0);
        let out = h.spectrum(1, heard(Some(-13.84), Some(-9.06)));
        assert_eq!(lines(&out)[0], "101 SPECTRUM");
        assert!(lines(&out)[1].contains(r#""channel":1"#) && lines(&out)[1].contains(r#""bands":[0,99]"#), "{out:?}");
        // how loud it is (#109), to a tenth; nothing measured (silence, Spotify) is null
        assert!(lines(&out)[1].contains(r#""lufs":-13.8"#) && lines(&out)[1].contains(r#""peak":-9.1"#), "{out:?}");
        let out = h.spectrum(1, heard(None, None));
        assert!(lines(&out)[1].contains(r#""lufs":null"#) && lines(&out)[1].contains(r#""peak":null"#), "{out:?}");
        // what the operator listens to is not what the arena sounds like (RP-125)
        h.core.add_pfl(0.0);
        assert!(h.spectrum(line::PFL, heard(Some(-13.84), None)).lines.is_empty());
        assert!(!h.spectrum(1, heard(None, None)).lines.is_empty());
    }

    /// Requirements: RP-128.
    /// Requirements: RP-184.
    #[test]
    fn an_alert_chimes_in_the_headphones_alone() {
        let (mut h, id) = hub();
        let add = r#"AUTOMATION ADD intermission-ends PARAMS {"chime":true,"before":60,"length":60}"#;
        let ends = |h: &mut Hub, now| {
            let _ = h.line(id, "MATCH SET PERIOD 1 CLOCK 19:00", now);
            let mut audio = h.line(id, "MATCH SET CLOCK 20:00", now).audio;
            audio.extend(h.tick(now + 50).audio);
            audio.extend(h.tick(now + 100).audio);
            audio
        };
        assert!(lines(&h.line(id, add, 0))[0].starts_with("201"));
        // no headphones: it is told, and not heard
        assert!(ends(&mut h, 0).is_empty());
        assert!(lines(&h.line(id, "INFO", 200))[1].contains("The intermission is soon over"));
        h.core.add_pfl(0.0);
        assert_eq!(ends(&mut h, 100_000), [Audio::Chime]);
        // once
        assert!(h.tick(101_000).audio.is_empty());
    }

    #[test]
    fn what_only_a_desk_heard_ends_when_it_goes() {
        let (mut h, id) = hub();
        h.core.add_pfl(0.0);
        assert!(!lines(&h.line(id, "HELLO 0.1 bench", 0))[1].contains("sound"));
        h.sound_port = Some(5271);
        assert!(lines(&h.line(id, "HELLO 0.1 bench", 0))[1].contains(r#""sound":5271"#));
        let p = line::PFL;
        h.output_of(p, 1, "lost", None, None, 0);
        h.output_of(p, 2, "off", None, Some("Desks"), 0);
        assert!(lines(&h.line(id, "PLAY PFL goals/a", 0))[0].starts_with("403 PLAY ERROR nobody hears"));
        // RP-147: with the message's ID for a screen that asks, in words again after TEXT
        assert_eq!(lines(&h.line(id, "MESSAGES IDS", 0)), ["202 MESSAGES OK"]);
        let out = h.line(id, "PLAY PFL goals/a", 0);
        let said = lines(&out);
        let why: Value = serde_json::from_str(said[0].strip_prefix("403 PLAY ERROR ").unwrap()).unwrap();
        assert!(why["id"].as_str().unwrap().starts_with("pfl.") && why["text"].as_str().unwrap().starts_with("nobody hears"), "{why}");
        h.line(id, "MESSAGES TEXT", 0);
        assert!(lines(&h.line(id, "PLAY PFL goals/a", 0))[0].starts_with("403 PLAY ERROR nobody hears"));
        h.output_of(p, 2, "ok", None, Some("Desks"), 0);
        h.line(id, "PLAY PFL goals/a", 0);
        let out = h.output_of(p, 2, "off", None, Some("Desks"), 1_000);
        assert!(matches!(out.audio[..], [Audio::Stop { .. }]), "{out:?}");
        // the box's own jack is there: it goes on for that
        h.output_of(p, 1, "ok", None, None, 1_000);
        h.output_of(p, 2, "ok", None, Some("Desks"), 1_000);
        h.line(id, "PLAY PFL goals/a", 1_000);
        assert!(h.output_of(p, 2, "off", None, Some("Desks"), 2_000).audio.is_empty());
        // pulled out: it ends, and does not start by itself when they are back
        assert!(matches!(h.output_of(p, 1, "lost", None, None, 3_000).audio[..], [Audio::Stop { .. }]));
        assert!(h.output_of(p, 1, "ok", None, None, 4_000).audio.is_empty());
    }

    #[test]
    fn a_replayed_lane_counts_as_a_take() {
        let (mut h, _) = hub();
        h.line(1, "PLAY 1-60 goals/a", 0);
        h.output(1, "lost", None, 1_000);
        let out = h.output(1, "ok", None, 2_000);
        assert_eq!(out.audio.len(), 1);
        assert_eq!(h.takes[&Addr { channel: 1, layer: Some(60) }], 2);
    }

    #[test]
    fn a_failure_from_the_audio_engine_ends_the_lane() {
        let (mut h, _) = hub();
        h.line(1, "PLAY 1-60 goals/a", 0);
        let out = h.failed(Addr { channel: 1, layer: Some(60) }, 500);
        assert_eq!(lines(&out)[0], "101 END");
        assert!(lines(&out)[1].contains(r#""reason":"FAILED""#), "{:?}", lines(&out));
    }

    /// Requirements: RP-42.
    #[test]
    fn the_output_is_an_event_and_its_return_replays_the_lanes() {
        let (mut h, id) = hub();
        h.line(id, "PLAY 1-60 goals/a", 0);
        let out = h.output(1, "lost", Some("unplugged".into()), 1_000);
        assert_eq!(
            lines(&out),
            [
                "101 OUTPUT",
                r#"{"seq":3,"rev":3,"channel":1,"output":"lost","error":"unplugged","outputs":[{"output":1,"name":"default","state":"lost","muted":false,"error":"unplugged"}]}"#
            ]
        );
        assert!(out.audio.is_empty());
        let out = h.output(1, "ok", None, 4_000);
        assert_eq!(
            out.audio,
            [Audio::Start { lane: Addr { channel: 1, layer: Some(60) }, clip: "goals/a".into(), from: 4_000, fade_in: crate::core::FADE }]
        );
        let out = h.line(id, "SUBSCRIBE", 4_000);
        assert!(lines(&out)[1].contains(r#""output":{"state":"ok","error":null}"#), "{:?}", lines(&out));
    }

    /// Requirements: RP-11, RP-12.
    #[test]
    fn stop_without_mix_is_instant_and_a_channel_is_no_lane() {
        let (mut h, id) = hub();
        h.line(id, "PLAY 1-60 goals/a", 0);
        let out = h.line(id, "STOP 1", 2_000);
        assert_eq!(lines(&out), ["401 STOP ERROR"]);
        assert!(out.audio.is_empty(), "the song plays on");
        let out = h.line(id, "STOP 1-60", 2_000);
        assert_eq!(out.audio, [Audio::Stop { lane: Addr { channel: 1, layer: Some(60) }, fade: 0 }, Audio::Hush { fade: 0 }]);
    }

    /// Requirements: RP-59.
    #[test]
    fn with_no_channels_the_state_says_so_and_a_lane_on_a_missing_channel_says_why() {
        let mut hub = Hub::new(Core::new(), Automation::boxed());
        let id = hub.connect();
        let out = hub.line(id, "INFO", 0);
        let state: Value = serde_json::from_str(&out.lines[1].1).unwrap();
        assert_eq!(state["channels"], json!({}));
        assert_eq!(state["setup"]["file"], Value::Null);
        assert!(state["setup"]["message"].as_str().unwrap().starts_with("No channels set up"), "{state}");
        let out = hub.line(id, r#"LANE ADD 3-10 "Bells""#, 0);
        assert_eq!(lines(&out), ["401 LANE ERROR channel 3 is not in Engine's setup (default.toml)"]);

        let mut hub = Hub::new(Core::with_channels([1, 3]), Automation::boxed());
        hub.setup_file = Some("/etc/ovdj/default.toml".into());
        let id = hub.connect();
        let state: Value = serde_json::from_str(&hub.line(id, "INFO", 0).lines[1].1).unwrap();
        assert_eq!(state["setup"], json!({"file": "/etc/ovdj/default.toml", "message": null}));
        assert_eq!(lines(&hub.line(id, r#"LANE ADD 3-10 "Bells""#, 0)), ["202 LANE OK"]);
        assert_eq!(lines(&hub.line(id, "LANE SET 4-10 AUTO ON", 0)), ["401 LANE ERROR channel 4 is not in Engine's setup (default.toml)"]);
    }

    /// Requirements: RP-33, RP-58.
    #[test]
    fn a_saved_state_with_lanes_on_a_channel_the_venue_lacks_warns() {
        let mut from = Hub::new(crate::script::standard(), Automation::boxed());
        let id = from.connect();
        from.line(id, "MIXER 1 DUCK 0.5", 0);
        let st: state::State = serde_json::from_str(&from.state_json()).unwrap();
        let mut hub = Hub::new(Core::with_channels([1]), Automation::boxed());
        hub.restore(st);
        assert_eq!(hub.core.channels[&1].lanes.len(), 6, "the saved lanes win");
        let w = hub.warning.clone().expect("a warning");
        assert!(w.contains("channel 2,") && w.contains("left out"), "{w}");
    }

    /// A song's in and out points are kept over a restart, and are not in a session: no unsaved change (#122).
    /// Requirements: RP-106.
    #[test]
    fn the_points_of_the_songs_are_kept_over_a_restart() {
        let core = || {
            let mut c = crate::script::standard();
            c.media.insert("goals/a".into(), crate::core::ClipInfo { length: 100_000, title: None, artist: None, art: None, ..Default::default() });
            c
        };
        let mut from = Hub::new(core(), Automation::boxed());
        let id = from.connect();
        assert_eq!(lines(&from.line(id, "POINTS goals/a IN 5000 OUT 40000", 0)), ["202 POINTS OK"]);
        assert_eq!(from.line(id, "POINTS goals/a", 0).lines[1].1, r#"{"in":5000,"out":40000}"#);
        assert_eq!(from.session_json()["modified"], json!(false));
        let mut hub = Hub::new(core(), Automation::boxed());
        hub.restore(serde_json::from_str(&from.state_json()).unwrap());
        let id = hub.connect();
        assert_eq!(hub.line(id, "POINTS goals/a", 0).lines[1].1, r#"{"in":5000,"out":40000}"#);
    }

    /// Requirements: RP-119.
    #[test]
    fn a_venues_song_is_heard_by_the_track_confirmed_and_kept_over_a_restart() {
        let disk = MemStore::default();
        let start = || Hub::new(Core::with_channels([1]), Automation::boxed()).with_store(Box::new(disk.clone()));
        let mut h = start();
        let id = h.connect();
        let run = |h: &mut Hub, l: &str| {
            let out = h.line(id, l, 0);
            let audio = h.for_the_edge(out.audio.clone());
            (lines(&out).first().map(|l| l.to_string()).unwrap_or_default(), audio)
        };
        run(&mut h, "LANE ADD 1-60 Goal");
        let list =
            r#"{"format":"ovdj-songs","version":1,"venue":"Rink","made":5,"songs":[{"clip":"goals/a","title":"A","length":100000,"mark":"m1"}]}"#;
        assert_eq!(run(&mut h, &format!("VENUE IMPORT {list}")).0, "201 VENUE OK");
        // Planned with before a track is confirmed: nothing for the sound edge, and no sound.
        let (said, audio) = run(&mut h, "LOADBG 1-60 venue:m1");
        assert_eq!((said.as_str(), audio.len()), ("202 LOADBG OK", 0));
        assert_eq!(run(&mut h, "PLAY 1-60").0, "404 PLAY ERROR no song of Goal is in the music folder");
        run(&mut h, "GAIN venue:m1 -3");
        let uri = "spotify:track:4uLU6hMCjMI75M1A2tKUQC".to_string();
        let lane = Addr { channel: 1, layer: Some(60) };
        let (_, audio) = run(&mut h, &format!("STREAMING MATCH venue:m1 {uri}"));
        assert_eq!(audio, [Audio::Gain { clip: uri.clone(), db: Some(-3.0) }, Audio::Cue { lane, clip: uri.clone(), from: 0 }]);
        let (_, audio) = run(&mut h, "PLAY 1-60");
        assert!(audio.contains(&Audio::Start { lane, clip: uri.clone(), from: 0, fade_in: 0 }), "{audio:?}");
        // Spotify could not play it: the lane with the venue's song ends.
        assert!(
            lines(&{
                h.line(id, "SUBSCRIBE STATE", 0);
                h.spotify_failed(&uri, 10)
            })
            .contains(&"101 END")
        );
        let mut h = start();
        assert_eq!((h.core.venues.lists.len(), h.core.media.contains_key("venue:m1")), (1, true));
        disk.clone().put_venues("[".into()).unwrap();
        assert!(start().warning.is_some_and(|w| w.contains("venues")));
        assert!(h.line(0, "PING", 0).audio.is_empty());
    }

    /// Requirements: RP-118.
    #[test]
    fn there_is_no_export_before_every_file_is_read() {
        let mut core = Core::new();
        core.media.insert("goals/a".into(), ClipInfo { length: 1000, ..Default::default() });
        core.reading = Some((1, 2));
        let mut h = Hub::new(core, Automation::boxed());
        h.epoch = 1_700_000_000;
        let id = h.connect();
        assert_eq!(
            lines(&h.line(id, "MEDIA EXPORT Rink", 0)),
            ["503 MEDIA FAILED the songs on this computer are still being read: try again in a moment"]
        );
        h.media_read(&MediaChange::default(), 1_000);
        let out = h.line(id, "MEDIA EXPORT Rink", 5_000);
        let v: Value = serde_json::from_str(lines(&out)[1]).unwrap();
        assert_eq!((v["made"].as_u64(), v["songs"].as_array().unwrap().len()), (Some(1_700_000_005), 1));
    }

    /// Requirements: RP-117.
    #[test]
    fn a_files_spotify_track_is_confirmed_and_kept_by_the_files_mark() {
        let disk = MemStore::default();
        let start = |clip: &str| {
            let mut c = Core::new();
            c.media.insert(clip.into(), ClipInfo { length: 1000, mark: Some("m1".into()), ..Default::default() });
            c.media.insert("demo".into(), ClipInfo::default());
            let mut h = Hub::new(c, Automation::boxed()).with_store(Box::new(disk.clone()));
            let id = h.connect();
            (h, id)
        };
        let uri = "spotify:track:4uLU6hMCjMI75M1A2tKUQC";
        let (mut h, id) = start("goals/a");
        // With Spotify off too: a link is a link. Nothing is looked up then.
        let out = h.line(id, "STREAMING MATCH goals/a https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=x", 0);
        assert_eq!((lines(&out), out.jobs.len()), (vec!["202 STREAMING OK"], 0));
        assert_eq!(
            lines(&h.line(id, "STREAMING MATCH demo spotify:track:4uLU6hMCjMI75M1A2tKUQC", 0)),
            ["403 STREAMING ERROR that song cannot be matched with a Spotify track"],
            "no mark"
        );
        assert_eq!(lines(&h.line(id, "STREAMING FIND goals/a", 0)), ["503 STREAMING FAILED Spotify is not set up in Engine"]);
        let kept = disk.clone().matches().unwrap().unwrap();
        assert_eq!(serde_json::from_str::<Value>(&kept).unwrap()["matches"], json!({"m1": uri}));
        assert!(!h.state_json().contains("spotify:track"), "not in the state, nor in a session");
        // The file renamed while the server was off: the same file.
        let (mut h, id) = start("goals/b");
        assert!(h.line(id, "CINF goals/b", 0).lines[1].1.contains(uri));
        assert_eq!(lines(&h.line(id, "STREAMING MATCH goals/b NONE", 0)), ["202 STREAMING OK"]);
        assert!(!h.line(id, "CINF goals/b", 0).lines[1].1.contains("spotify"));
        // Damaged: told, as they were confirmed by hand.
        disk.clone().put_matches("{".into()).unwrap();
        let (h, _) = start("goals/b");
        assert!(h.warning.as_deref().is_some_and(|w| w.contains("Spotify matches")));
    }

    /// The songs' own levels (#92) are kept over a restart and go to the audio edge again; they are no session's.
    /// Requirements: RP-108.
    #[test]
    fn the_songs_own_levels_are_kept_over_a_restart() {
        let (mut from, id) = hub();
        let out = from.line(id, "GAIN goals/a -3.5", 0);
        assert_eq!(lines(&out)[0], "202 GAIN OK");
        assert!(lines(&out).iter().any(|l| l.contains(r#""clip":"goals/a","db":-3.5"#)), "{out:?}");
        assert_eq!(lines(&from.line(id, "GAIN goals/a", 0)), ["201 GAIN OK", "-3.5"]);
        let saved: Value = serde_json::from_str(&from.state_json()).unwrap();
        assert_eq!(saved["gains"], json!({"goals/a": -3.5}));
        assert_eq!(from.session_json()["modified"], json!(false), "no unsaved change");
        let (mut hub, id) = hub();
        let audio = hub.restore(serde_json::from_value(saved).unwrap());
        assert!(audio.contains(&Audio::Gain { clip: "goals/a".into(), db: Some(-3.5) }));
        assert_eq!(lines(&hub.line(id, "GAIN goals/a", 0)), ["201 GAIN OK", "-3.5"]);
    }

    /// The settings (and `--ovr`) are only the first start's: the adapters saved win, also "none"; a state from before
    /// #40 (none saved) keeps what the server was started with.
    /// Requirements: RP-80, RP-116.
    #[test]
    fn the_adapters_are_saved_and_the_settings_only_a_first_start() {
        let mut from = Hub::new(crate::script::standard(), Automation::boxed());
        from.game.poller = true;
        let id = from.connect();
        let saved = |hub: &mut Hub| serde_json::from_str::<Value>(&hub.state_json()).unwrap();
        let back = |json: &Value, start: Adapters| {
            let mut hub = Hub::new(crate::script::standard(), Automation::boxed());
            (hub.game.gametime, hub.game.matchdata) = start;
            hub.restore(serde_json::from_value(json.clone()).unwrap());
            (hub.game.gametime, hub.game.matchdata)
        };
        const OFF: Adapters = (None, None);
        assert_eq!(lines(&from.line(id, "MATCH GAMETIME OVR", 0)), ["202 MATCH OK"]);
        let time = saved(&mut from);
        assert_eq!(time["adapters"], json!({"gametime": "ovr", "matchdata": null}));
        assert!(time.get("ovr").is_none());
        assert_eq!((back(&time, OFF), back(&time, OVR)), ((OVR.0, None), (OVR.0, None)));
        from.line(id, "MATCH GAMETIME OFF", 0);
        from.line(id, "MATCH OVR ON", 0);
        assert_eq!(back(&saved(&mut from), OFF), (None, OVR.1));
        from.line(id, "MATCH OVR OFF", 0);
        let mut old = saved(&mut from);
        assert_eq!(back(&old, OVR), OFF, "saved off, on in the settings");
        // From before #191: the one switch was for both.
        old.as_object_mut().unwrap().remove("adapters");
        assert_eq!((back(&old, OVR), back(&old, OFF)), (OVR, OFF), "none saved: as started");
        old["ovr"] = json!(true);
        assert_eq!(back(&old, OFF), OVR);
        old["ovr"] = json!(false);
        assert_eq!(back(&old, OVR), OFF);
        // Not in a session, so a switch is no unsaved change.
        assert_eq!(from.session_json()["modified"], json!(false));
    }

    #[test]
    fn the_state_has_the_match() {
        let mut hub = Hub::new(Core::new(), Automation::boxed());
        let id = hub.connect();
        for cmd in ["SUBSCRIBE", "INFO"] {
            let out = hub.line(id, cmd, 0);
            let state: Value = serde_json::from_str(&out.lines[1].1).unwrap();
            assert!(state["channels"].is_object(), "{cmd}");
            assert_eq!(state["match"]["score"], json!({"home": 0, "away": 0}), "{cmd}");
            assert_eq!(state["match"]["penalties"], json!([]), "{cmd}");
            assert_eq!(state["match"]["polling"], false, "{cmd}");
            assert_eq!(state["match"]["ovr"], false, "{cmd}");
            assert_eq!(state["match"]["on"], false, "{cmd}");
        }
    }

    /// Requirements: RP-52, RP-79.
    #[test]
    fn streaming_state_is_by_service() {
        let (mut h, id) = hub();
        let state: Value = serde_json::from_str(&h.line(id, "INFO", 0).lines[1].1).unwrap();
        assert_eq!(state["streaming"]["spotify"]["service"], "spotify");
        assert_eq!(state["streaming"]["spotify"]["state"], "off");
        assert!(state.get("spotify").is_none(), "only under streaming");
        // No Spotify here: the status is read, the rest refused; another service is not available at all.
        assert_eq!(lines(&h.line(id, "STREAMING SPOTIFY LOGIN", 0)), ["503 STREAMING FAILED Spotify is not set up in Engine"]);
        assert_eq!(
            lines(&h.line(id, "STREAMING LINK spotify:track:7ouMYWpwJ422jRcDASZB7P", 0)),
            ["503 STREAMING FAILED Spotify is not set up in Engine"]
        );
        assert_eq!(lines(&h.line(id, "STREAMING TIDAL", 0)), ["404 STREAMING ERROR Engine does not know the service TIDAL"]);
        // A new status is an event with its service, and the state follows it.
        let mut on = spotify_json(&spotify::Status::off("x"));
        on["state"] = "ready".into();
        let out = h.spotify_status(on.clone(), 0);
        assert_eq!(lines(&out)[0], "101 STREAMING");
        let event: Value = serde_json::from_str(lines(&out)[1]).unwrap();
        assert_eq!((event["service"].as_str(), event["state"].as_str()), (Some("spotify"), Some("ready")));
        let out = h.line(id, "STREAMING", 0);
        assert_eq!(lines(&out)[0], "201 STREAMING OK");
        assert_eq!(serde_json::from_str::<Value>(lines(&out)[1]).unwrap(), json!({"spotify": on}));
    }

    /// Requirements: RP-81, RP-82.
    #[test]
    fn the_streaming_tracks_learned_are_listed_and_kept_over_a_restart() {
        let disk = MemStore::default();
        let start = || {
            let mut core = crate::script::standard();
            core.media
                .insert("goals/a".into(), ClipInfo { length: 100_000, title: Some("A goal".into()), artist: None, art: None, ..Default::default() });
            let mut h = Hub::new(core, Automation::boxed()).with_store(Box::new(disk.clone()));
            let id = h.connect();
            (h, id)
        };
        let (mut h, id) = start();
        // Nothing learned yet: an empty list, with Spotify off too. Files are not streaming tracks.
        assert_eq!(lines(&h.line(id, "STREAMING TRACKS", 0)), ["200 STREAMING OK", ""]);
        let track = |id: &str, title: &str, artist: &str| spotify::Track {
            uri: format!("spotify:track:{id}"),
            title: title.into(),
            artist: artist.into(),
            ms: 200_000,
            art: (id == "b").then(|| "https://i.scdn.co/image/b".to_string()),
        };
        let job = Job { client: id, req: None, name: "STREAMING".into(), op: JobOp::Link("spotify:album:x".into()) };
        let tracks = vec![track("b", "Rock The Rink", "The Zambonis"), track("a", "Organ Fanfare", "Blue Line Band")];
        h.spotify_done(job, Done::Tracks(tracks), 0);
        let listed = [
            r#"{"clip":"spotify:track:a","title":"Organ Fanfare","artist":"Blue Line Band","length":200000}"#,
            r#"{"clip":"spotify:track:b","title":"Rock The Rink","artist":"The Zambonis","length":200000,"art":"https://i.scdn.co/image/b"}"#,
        ];
        let want: Vec<&str> = ["200 STREAMING OK"].into_iter().chain(listed).chain([""]).collect();
        assert_eq!(lines(&h.line(id, "STREAMING TRACKS", 0)), want, "by title");
        // Its length learned anew while it is on a lane, the lane's time is another: the screens are told (#135).
        h.line(id, "SUBSCRIBE STATE", 0);
        h.line(id, "LOADBG 1-20 spotify:track:a", 0);
        let total = |h: &mut Hub| h.core.info(Some(Addr { channel: 1, layer: Some(20) }), 0).unwrap()["time"]["total"].clone();
        assert_eq!(total(&mut h), 200_000);
        let job = || Job { client: id, req: None, name: "STREAMING".into(), op: JobOp::Link("spotify:track:a".into()) };
        let longer = spotify::Track { ms: 210_000, ..track("a", "Organ Fanfare", "Blue Line Band") };
        let out = h.spotify_done(job(), Done::Tracks(vec![longer]), 0);
        assert!(lines(&out).contains(&"101 MEDIA"), "{:?}", lines(&out));
        assert_eq!(total(&mut h), 210_000);
        let out = h.spotify_done(job(), Done::Tracks(vec![track("a", "Organ Fanfare", "Blue Line Band")]), 0);
        assert!(lines(&out).contains(&"101 MEDIA"));
        let out = h.spotify_done(job(), Done::Tracks(vec![track("a", "Organ Fanfare", "Blue Line Band")]), 0);
        assert!(!lines(&out).contains(&"101 MEDIA"), "nothing new");
        // After a restart they are known still: listed, and CINF has their title and artist.
        let (mut h, id) = start();
        assert_eq!(lines(&h.line(id, "STREAMING TRACKS", 0)), want);
        let out = h.line(id, "CINF spotify:track:b", 0);
        let cinf = serde_json::from_str::<Value>(lines(&out)[1]).unwrap();
        assert_eq!((cinf["title"].as_str(), cinf["art"].as_str()), (Some("Rock The Rink"), Some("https://i.scdn.co/image/b")));
        let out = h.line(id, "CINF spotify:track:a", 0);
        assert!(serde_json::from_str::<Value>(lines(&out)[1]).unwrap().get("art").is_none(), "no cover: no art key");
        // A damaged file is left alone: nothing known, and the server runs.
        disk.clone().put_tracks("{".into()).unwrap();
        let (mut h, id) = start();
        assert_eq!(lines(&h.line(id, "STREAMING TRACKS", 0)), ["200 STREAMING OK", ""]);
    }

    /// Requirements: RP-88. A file from before #82 (no covers) loads; once Spotify is ready each track without a
    /// cover is looked up once (not demo tracks, nor again at the next ready), and the cover found is kept.
    #[test]
    fn covers_are_fetched_for_tracks_learned_without_them() {
        let disk = MemStore::default();
        disk.clone()
            .put_tracks(
                r#"{"version":1,"tracks":[{"clip":"spotify:track:old","title":"Old","artist":"A","length":1000},
                   {"clip":"spotify:track:demo-x","title":"Demo","artist":"B","length":1000}]}"#
                    .into(),
            )
            .unwrap();
        let mut h = Hub::new(crate::script::standard(), Automation::boxed()).with_store(Box::new(disk.clone()));
        let id = h.connect();
        assert_eq!(lines(&h.line(id, "STREAMING TRACKS", 0)).len(), 4, "the old file loads");
        let mut ready = spotify_json(&spotify::Status::off("x"));
        ready["state"] = "ready".into();
        let out = h.spotify_status(ready.clone(), 0);
        let asked: Vec<String> = out.jobs.iter().map(|j| format!("{:?}", j.op)).collect();
        assert_eq!(asked, [r#"Learn("spotify:track:old")"#]);
        h.spotify_status(spotify_json(&spotify::Status::off("x")), 0);
        assert!(h.spotify_status(ready, 0).jobs.is_empty(), "asked once since the start");
        let found = spotify::Track {
            uri: "spotify:track:old".into(),
            title: "Old".into(),
            artist: "A".into(),
            ms: 1000,
            art: Some("https://i.scdn.co/image/o".into()),
        };
        let job = out.jobs.into_iter().next().unwrap();
        h.line(id, "SUBSCRIBE", 0);
        let out = h.spotify_done(job, Done::Tracks(vec![found]), 0);
        let got = lines(&out);
        assert_eq!(got.first().map(|l| l.split(' ').nth(1)), Some(Some("MEDIA")), "no answer, a MEDIA event: {got:?}");
        assert!(got[1].contains(r#""added":["spotify:track:old"]"#));
        assert!(disk.clone().tracks().unwrap().unwrap().contains("https://i.scdn.co/image/o"), "kept");
    }

    fn spotify_ready(h: &mut Hub) {
        let mut ready = spotify_json(&spotify::Status::off("x"));
        ready["state"] = "ready".into();
        h.spotify_status(ready, 0);
    }
    fn found(id: &str) -> Done {
        Done::Tracks(vec![spotify::Track { uri: format!("spotify:track:{id}"), title: "T".into(), artist: "A".into(), ms: 60_000, art: None }])
    }
    const TRACK: &str = "4uLU6hMCjMI75M1A2tKUQC";

    /// Requirements: RP-102 (#160): a track put in the plan is looked up first, as one added at the end.
    #[test]
    fn a_new_spotify_track_can_be_put_in_the_plan() {
        let (mut h, id) = hub();
        spotify_ready(&mut h);
        let out = h.line(id, &format!("LOADBG 1-60 spotify:track:{TRACK} PLAN 1"), 0);
        assert!(out.lines.is_empty() && out.jobs.len() == 1, "{out:?}");
        let out = h.spotify_done(out.jobs[0].clone(), found(TRACK), 10);
        assert_eq!(lines(&out)[0], "202 LOADBG OK");
    }

    /// Requirements: RP-22 (#160).
    #[test]
    fn a_command_resent_while_spotify_is_asked_runs_once() {
        let (mut h, id) = hub();
        spotify_ready(&mut h);
        h.line(id, "HELLO 0.1 desk", 0);
        let load = format!("REQ 7 LOADBG 1-60 spotify:track:{TRACK}");
        let job = h.line(id, &load, 0).jobs.remove(0);
        assert!(h.line(id, &load, 10).jobs.is_empty(), "it is on its way");
        // The screen comes back on a new connection and sends it again: the answer goes there.
        h.disconnect(id);
        let id = h.connect();
        h.line(id, "HELLO 0.1 desk", 20);
        assert!(h.line(id, &load, 20).jobs.is_empty());
        let out = h.spotify_done(job, found(TRACK), 30);
        assert_eq!(out.lines, [(id, "RES 7 202 LOADBG OK".to_string())]);
        assert_eq!(lines(&h.line(id, &load, 40)), ["RES 7 202 LOADBG OK"]);
        assert_eq!(h.core.channels[&1].lanes[&60].entries(), 1);
    }

    /// Requirements: RP-41 (#383): somebody tidies the music folder between two games.
    #[test]
    fn a_session_and_a_game_type_saved_before_follow_a_renamed_file() {
        let disk = MemStore::default();
        let info = |ms| ClipInfo { length: ms, ..Default::default() };
        let start = |clips: &[&str]| {
            let mut core = crate::script::standard();
            clips.iter().for_each(|c| drop(core.media.insert(c.to_string(), info(100_000))));
            let mut h = Hub::new(core, Automation::boxed()).with_store(Box::new(disk.clone()));
            let id = h.connect();
            (h, id)
        };
        let renamed = |from: &str, to: &str| MediaChange {
            added: vec![(to.into(), info(100_000))],
            renamed: vec![(from.into(), to.into())],
            ..Default::default()
        };
        let songs = |h: &Hub| {
            let l = h.core.info(Some(Addr { channel: 1, layer: Some(60) }), 0).unwrap();
            (
                l["background"]["clip"].clone(),
                l["background"].get("missing").is_some(),
                l["waiting"][0]["clip"].clone(),
                l["starts"].clone(),
                l["ends"].clone(),
            )
        };
        let (mut h, id) = start(&["goals/a", "goals/b"]);
        for l in ["LOADBG 1-60 goals/a SEEK 500", "ENDPOINT 1-60 goals/a 9000", "LOADBG 1-60 goals/b", "SESSION SAVE s"] {
            assert!(lines(&h.line(id, l, 0))[0].starts_with("202 "), "{l}");
        }
        let game_type = h.line(id, "GAMETYPE GET", 0).lines[1].1.clone();
        // renamed twice, with a restart between
        h.media(&renamed("goals/a", "goals/x"), 0);
        let (mut h, id) = start(&["goals/x", "goals/b"]);
        h.restore(serde_json::from_str(&disk.state().unwrap()).unwrap());
        h.media(&renamed("goals/x", "goals/moved a"), 0);
        let now = (json!("goals/moved a"), false, json!("goals/b"), json!({"goals/moved a": 500}), json!({"goals/moved a": 9_000}));
        for load in ["SESSION LOAD s".to_string(), format!("GAMETYPE LOAD {game_type}")] {
            h.line(id, "SESSION NEW", 0);
            assert!(lines(&h.line(id, &load, 0))[0].starts_with("20"), "{load}");
            assert_eq!(songs(&h), now, "{load}");
            if load.starts_with("SESSION") {
                assert_eq!(h.session_json(), json!({"name": "s", "modified": false}), "nothing to save");
            }
        }
        let checked: Value = serde_json::from_str(&h.line(id, &format!("GAMETYPE CHECK {game_type}"), 0).lines[1].1).unwrap();
        assert_eq!(checked["missing"], json!([]));
        // Another file has the old name now: that is the one that is meant.
        h.media(&MediaChange { added: vec![("goals/a".into(), info(50_000))], ..Default::default() }, 0);
        h.line(id, "SESSION LOAD s", 0);
        assert_eq!(songs(&h).0, "goals/a");
        // Back to the name it had: nothing is left of the way there.
        h.media(&MediaChange { removed: vec!["goals/a".into()], ..Default::default() }, 0);
        h.media(&renamed("goals/moved a", "goals/a"), 0);
        assert_eq!(h.core.renamed.get("goals/a"), None);
        assert_eq!(h.core.renamed.get("goals/x").map(String::as_str), Some("goals/a"));
    }

    /// Requirements: RP-64 (#160): a file that is not here is missing after a restart too, until it turns up.
    #[test]
    fn a_song_the_folder_lacks_is_missing_after_a_restart() {
        let disk = MemStore::default();
        let (mut h, id) = hub();
        h = h.with_store(Box::new(disk.clone()));
        h.line(id, "LOADBG 1-60 goals/a", 0);
        let mut h = Hub::new(crate::script::standard(), Automation::boxed());
        h.restore(serde_json::from_str(&disk.state().unwrap()).unwrap());
        let id = h.connect();
        h.line(id, "SUBSCRIBE", 0);
        let cue = |h: &Hub| h.core.info(Some(Addr { channel: 1, layer: Some(60) }), 0).unwrap()["background"].clone();
        assert_eq!(cue(&h)["missing"], true);
        let change = MediaChange { added: vec![("goals/a".into(), ClipInfo { length: 1_000, ..Default::default() })], ..Default::default() };
        assert!(lines(&h.media(&change, 0)).contains(&"101 LOADBG"), "the lane's screens hear that it is there");
        assert!(cue(&h).get("missing").is_none());
    }

    /// Requirements: RP-46 (#375): the scripts hear of the hand-overs at the start, and what they change is saved then.
    #[test]
    fn the_session_is_known_after_every_restart() {
        let disk = MemStore::default();
        let start = || {
            let mut core = crate::script::standard();
            core.media.insert("goals/a".into(), ClipInfo { length: 100_000, ..Default::default() });
            Hub::new(core, Automation::boxed()).with_store(Box::new(disk.clone()))
        };
        let mut h = start();
        let id = h.connect();
        for l in ["LOADBG 1-60 goals/a", "LOADBG 1-20 goals/a", r#"SESSION SAVE "x y""#, "LANE SET 1-60 THEN 1-20 BEAT 8"] {
            assert!(lines(&h.line(id, l, 0))[0].starts_with("202 "));
        }
        for n in 1..4 {
            let mut h = start();
            h.restore(serde_json::from_str(&disk.state().unwrap()).unwrap());
            assert_eq!(h.session_json(), json!({"name": "x y", "modified": true}), "restart {n}");
            let saved: Value = serde_json::from_str(&disk.state().unwrap()).unwrap();
            assert_eq!(saved["session"], "x y", "saved at restart {n}");
        }
    }

    /// Requirements: RP-17 (#160): a song that failed as the next press came does not end the one that press started.
    #[test]
    fn a_failure_of_an_earlier_song_is_dropped() {
        let (mut h, id) = hub();
        let lane = Addr { channel: 1, layer: Some(60) };
        h.line(id, "PLAY 1-60 goals/a", 0);
        h.line(id, "STOP 1-60", 10);
        h.line(id, "PLAY 1-60 goals/a", 10);
        assert!(h.failed_take(lane, 1, 20).lines.is_empty());
        assert!(lines(&h.failed_take(lane, 2, 20))[1].contains("FAILED"));
    }

    /// The format is the game's, as the teams are: over a restart, into the next game, and in a session's file. The
    /// venue's own are the server's. One as before it was there is not written, so that no saved session changed.
    /// Requirements: RP-151.
    #[test]
    fn the_game_format_is_kept_with_the_game() {
        let mut hub = Hub::new(crate::script::standard(), Automation::boxed());
        let id = hub.connect();
        assert!(!hub.state_json().contains("format"));
        assert_eq!(lines(&hub.line(id, "MATCH FORMAT SAVE U12 PERIODS 2 LENGTH 15:00", 0)), ["202 MATCH OK"]);
        hub.line(id, "SESSION SAVE Cup", 0);
        hub.line(id, "MATCH GAME 7", 0);
        hub.line(id, "SESSION RESTART", 0);
        assert_eq!(hub.game.format.name, "U12");
        let mut again = Hub::new(crate::script::standard(), Automation::boxed());
        again.restore(serde_json::from_str(&hub.state_json()).unwrap());
        assert_eq!((again.game.format.clone(), again.game.formats.len()), (hub.game.format.clone(), 1));
        hub.line(id, "MATCH FORMAT USE 3x20", 0);
        hub.line(id, "SESSION LOAD Cup FRESH", 0);
        assert_eq!((hub.game.format.periods, hub.game.format.length), (2, 900));
    }

    /// A score that is not OVR's is saved while OVR gives the match data, and no player's name with it.
    /// Requirements: RP-50, RP-115.
    #[test]
    fn a_score_by_hand_next_to_ovrs_match_data_is_saved() {
        let mut hub = Hub::new(crate::script::standard(), Automation::boxed());
        hub.game.poller = true;
        let id = hub.connect();
        hub.line(id, "MATCH MATCHDATA OVR", 0);
        hub.line(id, "MATCH GAME 1", 0);
        hub.feed_page(Source::Ovr, "1", crate::ovr::parse_events(include_str!("../tests/ovr/events-live-1.html")).unwrap());
        assert_eq!(lines(&hub.line(id, "MATCH SET SCORE 3 2 PERIOD 2", 0)), ["202 MATCH OK"]);
        assert_eq!(hub.game.json()["mismatch"], json!(true));
        let saved = hub.state_json();
        assert!(!saved.contains("Testsson"));
        let mut again = Hub::new(crate::script::standard(), Automation::boxed());
        again.restore(serde_json::from_str(&saved).unwrap());
        assert_eq!((again.game.time.score, again.game.time.period), ((3, 2), 2));
        // Set over OVR's own score it is saved as well; what OVR reports is not.
        hub.line(id, "MATCH GAMETIME OVR", 0);
        assert_eq!(hub.show().match_.score, (3, 2), "the last by hand");
        hub.line(id, "MATCH SET HOME 7", 0);
        assert_eq!(hub.show().match_.score, (7, 1));
    }

    /// A hub with these instances: what each script does in `run`.
    fn automated(runs: &[&str]) -> (Hub, Id) {
        let (mut h, id) = hub();
        h.core.media.insert("pause/p".into(), ClipInfo { length: 200_000, ..Default::default() });
        let text = |run: &str| format!("return {{ name = \"T\", run = function() {run} end }}");
        let all: Vec<(String, String)> = runs.iter().enumerate().map(|(i, r)| (format!("t{i}"), text(r))).collect();
        h.scripts(&all, 0);
        for (i, _) in all {
            let out = h.line(id, &format!("AUTOMATION ADD {i}"), 0);
            assert_eq!(lines(&out)[0], "201 AUTOMATION OK", "{:?}", lines(&out));
        }
        (h, id)
    }

    /// What the scripts logged and sent since the start.
    fn logged(h: &Hub) -> Vec<String> {
        let one = |e: &ports::Entry| e.0.get("line").or(e.0.get("text")).and_then(Value::as_str).unwrap_or_default().to_string();
        h.automation.log(1000).iter().map(one).collect()
    }

    /// Requirements: RP-161.
    #[test]
    fn two_scripts_that_answer_each_other_for_ever_are_stopped_and_the_music_goes_on() {
        let (mut h, id) = automated(&[
            "ovdj.on(\"lane_start\", function(e) if e.lane == \"1-60\" then ovdj.stop(\"1-60\") end end)",
            "ovdj.on(\"lane_stop\", function(e) if e.lane == \"1-60\" then ovdj.play(\"1-60\", {clip = \"goals/a\"}) end end)",
        ]);
        h.line(id, "PLAY 2-10 pause/p", 0);
        h.line(id, "PLAY 1-60 goals/a", 10);
        let errors: Vec<Value> = h.automation.json().as_array().unwrap().iter().map(|i| i["error_id"].clone()).collect();
        assert_eq!(errors, ["automation.answers_others", "automation.answers_others"]);
        assert!(h.core.running(20).iter().any(|(a, _)| a.to_string() == "2-10"));
        assert_eq!(lines(&h.line(id, "PLAY 1-20 pause/p", 30))[0], "202 PLAY OK");
    }

    /// The hub goes on until `to`, ms, as the server lets it.
    fn on_until(h: &mut Hub, from: u64, to: u64) {
        (from..to).step_by(50).for_each(|now| drop(h.tick(now)));
    }

    /// The error of each instance.
    fn errors(h: &Hub) -> Vec<String> {
        h.automation.json().as_array().unwrap().iter().map(|i| i["error"].as_str().unwrap_or_default().into()).collect()
    }

    /// Requirements: RP-161.
    #[test]
    fn scripts_that_answer_each_other_slowly_are_stopped_too_and_say_which_they_are() {
        let on = |from: &str, to: &str, wait: u32| {
            format!(
                "ovdj.on(\"lane_start\", function(e) if e.lane == \"{from}\" then ovdj.after({wait}, function() ovdj.play(\"{to}\", {{clip = \"goals/a\"}}) end) end end)"
            )
        };
        // one that only listens, and answers with what nobody hears, goes on
        let duck = "ovdj.on(\"lane_start\", function() ovdj.send(\"MIXER 1-20 VOLUME 0.5\") end)";
        for wait in [50, 1_000] {
            let (mut h, id) = automated(&[&on("1-50", "1-60", wait), duck, &on("1-60", "1-50", wait)]);
            h.line(id, "AUTOMATION SET 3 NAME \"Second\"", 0);
            h.line(id, "PLAY 2-10 pause/p", 0);
            h.line(id, "PLAY 1-50 goals/a", 10);
            on_until(&mut h, 50, 60_000);
            let they = |other: &str| format!("it and {other} started each other again and again, so they were stopped");
            assert_eq!(errors(&h), [they("Second"), String::new(), they("T")], "{wait}");
            let plays = logged(&h).iter().filter(|l| l.starts_with("PLAY")).count();
            assert_eq!(plays, 2 * 20, "{wait}");
            assert!(h.core.running(60_000).iter().any(|(a, _)| a.to_string() == "2-10"));
        }
        // one alone
        let (mut h, id) = automated(&[&on("1-60", "1-60", 50).replace("lane_start", "song_start")]);
        h.line(id, "PLAY 1-60 goals/a", 10);
        on_until(&mut h, 50, 10_000);
        assert_eq!(errors(&h), ["it started itself again and again, so it was stopped"]);
    }

    /// Requirements: RP-161.
    #[test]
    fn a_script_that_does_much_on_purpose_goes_on() {
        // a wait that begins the next one is no answer
        let count = "local function on() ovdj.send(\"MIXER 1-20 VOLUME 0.5\") ovdj.play(\"1-60\", {clip = \"goals/a\"}) ovdj.after(200, on) end
            ovdj.on(\"pressed\", on)";
        // nor is what a person does, however often
        let stop = "ovdj.on(\"song_start\", function(e) if e.lane == \"1-50\" then ovdj.stop(\"1-50\") end end)";
        let (mut h, id) = automated(&[count, stop]);
        h.line(id, "LOADBG 1-20 pause/p", 0);
        h.line(id, "PLAY 1-20", 10);
        for n in 0..600 {
            h.line(id, "PLAY 1-50 goals/a", n * 100 + 20);
            h.tick(n * 100 + 50);
        }
        assert_eq!(errors(&h), ["", ""]);
        let sent = logged(&h);
        assert!(sent.iter().any(|l| l.starts_with("PLAY 1-60")) && sent.iter().any(|l| l == "STOP 1-50"), "{sent:?}");
    }

    /// Requirements: RP-179.
    #[test]
    fn a_script_knows_the_time_and_when_the_game_of_today_starts() {
        let (h, id) = automated(&["ovdj.on(\"pressed\", function() local s = ovdj.state() ovdj.log(s.start, s.wall) end)"]);
        let mut h = h.with_clock(Box::new(|now| Stamp {
            ms: now,
            up: now,
            sure: true,
            text: format!("2026-12-{}T09:58:30.500+01:00", if now < 1_000 { 20 } else { 21 }),
        }));
        (h.game.gametime, h.game.matchdata) = crate::game::OVR;
        h.line(id, "MATCH GAME 1", 0);
        h.feed_page(Source::Ovr, "1", crate::ovr::parse_events(include_str!("../tests/ovr/events-live-1.html")).unwrap());
        let mut says = |now| {
            h.line(id, "LOADBG 1-60 goals/a", now);
            h.line(id, "PLAY 1-60", now);
            h.automation.log(1)[0].0["text"].as_str().unwrap().to_string()
        };
        assert_eq!(says(10), "10:05 35910.5");
        // tomorrow it is not today's game
        assert_eq!(says(2_000), "nil 35910.5");
    }

    /// Requirements: RP-207.
    #[test]
    fn a_panel_hears_who_follows_what_plays_and_whether_it_is_heard() {
        let (mut h, desk) = hub();
        let (panel, phone) = (h.connect(), h.connect());
        let status = |h: &mut Hub, now| serde_json::from_str::<Value>(&h.line(panel, "STATUS", now).lines[1].1).unwrap();
        assert_eq!(status(&mut h, 0)["screens"], 1, "whoever only asks is no screen");
        h.line(phone, "SUBSCRIBE STATE", 0);
        assert_eq!(status(&mut h, 0)["screens"], 2);
        h.disconnect(phone);
        assert_eq!(status(&mut h, 0)["screens"], 1);
        // one from another computer that has said its name and is not paired (RP-217); it is no screen yet
        let new = h.connect_from(false);
        assert_eq!(status(&mut h, 0)["asking"], false);
        h.line(new, "HELLO 0.1 phone", 0);
        assert_eq!((status(&mut h, 0)["asking"].clone(), status(&mut h, 0)["screens"].clone()), (json!(true), json!(1)));
        let pin = h.pairing.pin(0).0.unwrap();
        h.line(new, &format!("PAIR {pin} phone"), 0);
        assert_eq!(status(&mut h, 0)["asking"], false);
        assert_eq!(status(&mut h, 0)["playing"], Value::Null);
        h.line(desk, "PLAY 1-60 goals/a", 10);
        assert_eq!(status(&mut h, 20)["playing"]["title"], "a", "a file without a title is called what it is called");
        let song = status(&mut h, 1_010)["playing"].clone();
        assert_eq!(song["clip"], "goals/a", "what THUMBNAIL takes");
        assert_eq!((song["position"].clone(), song["length"].clone()), (json!(1_000), json!(h.core.file("goals/a").unwrap().length)));
        assert_eq!(lines(&h.line(panel, "STATUS NOW", 30)), ["403 STATUS ERROR"]);
        // a game is on from its first period to its end, an intermission too, but not one that was left long ago
        assert_eq!(status(&mut h, 30)["game"], false);
        h.line(desk, "MATCH SET PERIOD 1 RUN ON", 30);
        h.line(desk, "MATCH SET RUN OFF", 1_000);
        assert_eq!(status(&mut h, 2_000)["game"], true);
        // nor does a restart make an end of it (#582)
        let mut again = hub().0;
        again.restore(serde_json::from_str(&h.state_json()).unwrap());
        assert_eq!((again.game_on(5_000), again.quiet(5_000), again.game_on(40 * 60_000)), (true, false, false));
        h.line(desk, "INFO", 40 * 60_000); // what happened meanwhile is told here
        assert_eq!(status(&mut h, 40 * 60_000)["game"], false);
        let heard = |h: &mut Hub, state: &str| {
            let output = crate::core::OutputState { state: state.into(), ..crate::core::OutputState::new("default", false) };
            h.core.channels.values_mut().for_each(|c| c.outputs = vec![output.clone()]);
            status(h, 40)["sound"] == true
        };
        assert_eq!(["ok", "lost", "missing", "off"].map(|s| heard(&mut h, s)), [true, false, false, true]);
    }

    /// Requirements: RP-197.
    #[test]
    fn a_box_is_not_updated_while_it_plays_or_a_game_is_on() {
        let (mut h, id) = automated(&[]);
        const MIN: u64 = 60_000;
        let said = |o: Out| o.lines.iter().map(|l| l.1.clone()).collect::<Vec<_>>();
        assert!(said(h.line(id, "UPDATE", 0))[0].starts_with("501 UPDATE FAILED"));
        h.line(id, "SUBSCRIBE", 0);
        let news = said(h.update(json!({"state": "none", "running": "1.0"}), 0)).join(" ");
        assert!(news.contains("UPDATE") && news.contains("1.0"), "{news}");
        for not in ["UPDATE INSTALL", "UPDATE LATER"] {
            assert!(said(h.line(id, not, 0))[0].starts_with("403 UPDATE ERROR"), "{not}");
        }
        // only one that is ready is installed, and only one that waits is put off
        for (state, yes, no) in [("ready", "INSTALL", "LATER"), ("waiting", "LATER", "INSTALL")] {
            h.update(json!({"state": state, "version": "1.1", "running": "1.0"}), 0);
            let out = h.line(id, &format!("UPDATE {yes}"), 0);
            assert!(out.lines.is_empty() && matches!(out.jobs[..], [Job { op: JobOp::Update(_), .. }]), "{state}");
            assert!(said(h.line(id, &format!("UPDATE {no}"), 0))[0].starts_with("403 UPDATE ERROR"), "{state}");
        }
        assert!(said(h.web_port(80, 0)).join(" ").contains(r#""port":80"#));
        let quiet = |h: &mut Hub, now| {
            let l = h.line(id, "UPDATE", now).lines;
            serde_json::from_str::<Value>(&l.last().unwrap().1).unwrap()["quiet"] == true
        };
        assert!(quiet(&mut h, 0));
        // a song
        h.line(id, "LOADBG 1-60 goals/a", 10);
        h.line(id, "PLAY 1-60", 20);
        assert!(!quiet(&mut h, 30));
        h.line(id, "STOP 1-60", 40);
        assert!(quiet(&mut h, MIN));
        // a game by hand: also in the intermission, and not when it was left there long ago
        h.line(id, "MATCH SET PERIOD 1", MIN);
        h.line(id, "MATCH SET CLOCK 12:00", MIN);
        assert!(!quiet(&mut h, 2 * MIN));
        assert!(!quiet(&mut h, 20 * MIN));
        assert!(quiet(&mut h, 40 * MIN));
    }

    /// A hub whose wall clock is set by what is given, ms; at 0 it is 18:00.
    fn hub_with_a_clock_to_set() -> (Hub, Id, std::sync::Arc<std::sync::atomic::AtomicI64>) {
        let (h, id) = hub();
        let by = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(0));
        let set = by.clone();
        // 2026-12-28
        const SIX: u64 = 1_798_480_800_000;
        let clock = move |now| Stamp { up: now, ..Stamp::utc((SIX + now).saturating_add_signed(set.load(std::sync::atomic::Ordering::Relaxed))) };
        (h.with_clock(Box::new(clock)), id, by)
    }

    /// Requirements: RP-237.
    #[test]
    fn the_computer_stays_awake_for_a_song_and_for_a_game() {
        let (mut h, id) = hub();
        assert!(!h.awake(0));
        h.line(id, "PLAY 1-60 goals/a", 10);
        assert!(h.awake(20));
        // one left on pause overnight does not
        h.line(id, "PAUSE 1-60", 1_000);
        assert!(!h.awake(2_000));
        h.line(id, "MATCH SET PERIOD 1 CLOCK 5:00 RUN ON", 3_000);
        assert!(h.awake(4_000));
        h.line(id, "MATCH SET RUN OFF", 5_000);
        assert!(h.awake(20 * 60_000), "an intermission");
        assert!(!h.awake(5_000 + BREAK));
    }

    /// The kit has no battery clock, and gets the time in the middle of a game (#585). Requirements: RP-218.
    #[test]
    fn a_game_goes_on_when_the_computers_clock_is_set() {
        const DAY: i64 = 86_400_000;
        let set = |by: &std::sync::Arc<std::sync::atomic::AtomicI64>, to: i64| by.store(to, std::sync::atomic::Ordering::Relaxed);
        for jump in [3 * DAY, -3 * DAY, 3_600_000, -3_600_000] {
            let (mut h, id, by) = hub_with_a_clock_to_set();
            h.line(id, "PLAY 1-60 goals/a", 10);
            h.line(id, "STOP 1-60", 500);
            h.line(id, "MATCH SET PERIOD 1 CLOCK 19:50 RUN ON", 1_000);
            h.line(id, "MATCH SET RUN OFF", 3_000);
            set(&by, jump);
            let game = |h: &mut Hub, now| serde_json::from_str::<Value>(&h.line(id, "STATUS", now).lines[1].1).unwrap()["game"] == true;
            assert!(game(&mut h, 29 * 60_000), "{jump}");
            // and over a restart
            let mut again = hub_with_a_clock_to_set();
            set(&again.2, jump);
            again.0.restore(serde_json::from_str(&h.state_json()).unwrap());
            assert!(game(&mut again.0, 60_000), "{jump}");
            assert!(!game(&mut h, 31 * 60_000), "{jump}: it is left after half an hour all the same");
            // the next song belongs to the same game in the play log
            h.line(id, "PLAY 1-60 goals/a", 32 * 60_000);
            let games = crate::playlog::answer(&crate::playlog::PlayLogOp::Games, &h.plays.file().read().unwrap()).unwrap();
            assert_eq!(games.as_array().unwrap().len(), 1, "{jump}: {games}");
        }
        // what is saved is right at once, also when no screen says anything after the clock is set
        let (mut h, id, by) = hub_with_a_clock_to_set();
        h.line(id, "MATCH SET PERIOD 1 CLOCK 5:00 RUN ON", 1_000);
        h.line(id, "MATCH SET RUN OFF", 2_000);
        set(&by, 3_600_000);
        h.tick(3_000);
        let (mut again, id, by) = hub_with_a_clock_to_set();
        set(&by, 3_600_000);
        again.restore(serde_json::from_str(&h.saved).unwrap());
        assert_eq!(serde_json::from_str::<Value>(&again.line(id, "STATUS", 5_000).lines[1].1).unwrap()["game"], true);
        // the clock by hand goes when it is set, and the engine is killed: no more time has gone than has
        let (mut h, id, by) = hub_with_a_clock_to_set();
        h.line(id, "MATCH SET PERIOD 1 CLOCK 10:00 RUN ON", 1_000);
        h.tick(2_000);
        set(&by, DAY);
        h.tick(5_000);
        let (mut again, _, by) = hub_with_a_clock_to_set();
        set(&by, DAY + 8_000);
        again.restore(serde_json::from_str(&h.state_json()).unwrap());
        assert_eq!((again.game.time.clock.as_deref(), again.game.time.running), (Some("10:07"), Some(true)));
        // a clock that is only trimmed is not set
        set(&by, DAY + 9_000);
        again.tick(1_000);
        assert!(!again.clock_set);
    }

    /// The entrance goes by the clock as it now is (#587). Requirements: RP-178, RP-218.
    #[test]
    fn the_countdown_is_planned_again_when_the_computers_clock_is_set() {
        // the clock is set after 20 s; when "Entrance" is told, and when the entrance plays, s after 18:00 as the engine counts
        for (jump, told, enters) in [
            (0, Some(150), Some(180)),
            (60, Some(90), Some(120)),
            (-60, Some(210), Some(240)),
            (30, Some(120), Some(150)),
            // the entrance's time has passed: at once; the start has: never
            (170, None, Some(21)),
            (300, None, None),
        ] {
            let (mut h, id, by) = hub_with_a_clock_to_set();
            h.core.media.insert("pause/warm".into(), ClipInfo { length: 3_000_000, ..Default::default() });
            for l in [
                "LOADBG 1-20 pause/warm",
                "LOADBG 1-60 goals/a",
                "AUTOMATION ADD countdown PARAMS {\"start\":\"18:04\",\"warmup\":\"1-20\",\"home\":\"1-60\",\"before\":60,\"ahead\":30,\"fade\":0,\"quiet\":false}",
                "PLAY 1-20",
            ] {
                h.line(id, l, 0);
            }
            let (mut said, mut entered) = (None, None);
            for s in 1..300 {
                if s == 20 {
                    by.store(jump * 1_000, std::sync::atomic::Ordering::Relaxed);
                }
                h.tick(s * 1_000);
                let log = format!("{:?}", h.automation.log(50));
                if log.contains("Entrance") {
                    said.get_or_insert(s);
                }
                if h.core.at(crate::line::parse_addr("1-60").unwrap()).is_some_and(|l| l.fg.is_some()) {
                    entered.get_or_insert(s);
                }
            }
            assert_eq!(errors(&h), [""], "{jump}");
            let near = |a: Option<u64>, b: Option<u64>| a.is_some() == b.is_some() && a.unwrap_or(0).abs_diff(b.unwrap_or(0)) <= 1;
            assert!(near(said, told) && near(entered, enters), "{jump}: {said:?} {entered:?}, wanted {told:?} {enters:?}");
        }
    }

    /// Requirements: RP-218 (#587).
    #[test]
    fn an_alert_at_a_time_is_told_again_when_the_computers_clock_is_set() {
        let (mut h, id, by) = hub_with_a_clock_to_set();
        h.line(id, "AUTOMATION ADD alert PARAMS {\"text\":\"Doors\",\"time\":\"18:03\",\"before\":60}", 0);
        let mut at = 0;
        let mut left = |s: u64, set: i64| {
            by.store(set * 1_000, std::sync::atomic::Ordering::Relaxed);
            on_until(&mut h, at * 1_000, s * 1_000);
            at = s;
            let st: Value = serde_json::from_str(&h.line(id, "INFO", s * 1_000).lines.last().unwrap().1).unwrap();
            st["alerts"].as_array().and_then(|a| Some(a.first()?["left"].as_u64()? / 1_000))
        };
        assert_eq!([left(100, 0), left(130, 0)], [None, Some(50)]);
        // half a minute forward; then two back, where it is too early, and it comes again
        assert_eq!([left(131, 30), left(132, -120), left(290, -120)], [Some(19), None, Some(10)]);
    }

    /// Requirements: RP-241 (#921).
    #[test]
    fn a_lane_is_played_at_a_time_to_the_second_and_again_when_the_clock_is_set() {
        let (mut h, id, by) = hub_with_a_clock_to_set();
        h.line(id, "LOADBG 1-60 goals/a", 0);
        h.line(id, "AUTOMATION ADD lane-at PARAMS {\"lane\":\"1-60\",\"time\":\"18:02:50\"}", 0);
        let mut at = 0;
        // when it began, in seconds
        let mut began = |h: &mut Hub, to: u64, set: i64| {
            by.store(set * 1_000, std::sync::atomic::Ordering::Relaxed);
            let all: Vec<u64> = (at * 1_000..to * 1_000)
                .step_by(50)
                .filter(|now| h.tick(*now).audio.iter().any(|a| matches!(a, Audio::Start { .. })))
                .map(|now| now / 1_000)
                .collect();
            at = to;
            all
        };
        assert_eq!(began(&mut h, 300, 0), [170], "once");
        h.line(id, "STOP 1-60", 300_000);
        h.line(id, "LOADBG 1-60 goals/a", 300_000);
        // back to 18:02:00, and half a minute forward when it is nearly there
        assert_eq!((began(&mut h, 310, -180), began(&mut h, 400, -150)), (vec![], vec![320]));
        // it plays already
        h.line(id, "AUTOMATION SET 1 PARAMS {\"lane\":\"1-60\",\"time\":\"18:05:00\"}", 400_000);
        h.line(id, "PLAY 1-60 goals/a", 440_000);
        assert_eq!(began(&mut h, 460, -150), Vec::<u64>::new());
        assert!(errors(&h).iter().all(String::is_empty), "{:?}", errors(&h));
    }

    /// Requirements: RP-241 (#921). The lane as the Party preset has it: it does not start over by itself.
    #[test]
    fn a_countdown_that_was_tried_plays_at_midnight_every_day() {
        let (mut h, id, by) = hub_with_a_clock_to_set();
        h.core.media.insert("goals/b".into(), ClipInfo { length: 90_000, title: None, artist: None, art: None, ..Default::default() });
        h.line(id, "LANE ADD 1-90 Countdown AUTO ON", 0);
        h.line(id, "LOADBG 1-90 goals/a", 0);
        h.line(id, "LOADBG 1-90 goals/b", 0);
        // it is 18:00: on to 23:58, and the next day too
        const TO_358: i64 = (5 * 60 + 58) * 60;
        by.store(TO_358 * 1_000, std::sync::atomic::Ordering::Relaxed);
        h.line(id, "AUTOMATION ADD lane-at PARAMS {\"lane\":\"1-90\",\"time\":\"23:59:50\"}", 0);
        // what began until then, and when, in seconds
        let began = |h: &mut Hub, from: u64, to: u64| -> Vec<(u64, String, u64)> {
            let starts = |now: u64, o: Out| {
                let of = |a| if let Audio::Start { clip, from, .. } = a { Some((now / 1_000, clip, from)) } else { None };
                o.audio.into_iter().filter_map(of).collect::<Vec<_>>()
            };
            (from * 1_000..to * 1_000).step_by(50).flat_map(|now| starts(now, h.tick(now))).collect()
        };
        // tried, and it has played all it has
        h.line(id, "PLAY 1-90", 1_000);
        h.line(id, "STOP 1-90", 2_000);
        h.line(id, "PLAY 1-90", 3_000);
        h.line(id, "STOP 1-90", 4_000);
        assert_eq!(h.line(id, "PLAY 1-90", 5_000).lines[0].1.split(' ').next(), Some("404"));
        assert_eq!(began(&mut h, 5, 115)[..1], [(110, "goals/a".into(), 0)]);
        // the day after, with the song left on pause
        h.line(id, "PAUSE 1-90", 115_000);
        by.store((TO_358 + 24 * 3600 - 120) * 1_000, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(began(&mut h, 120, 235)[..1], [(230, "goals/a".into(), 0)]);
        // a time just after midnight is waited for from before it
        h.line(id, "STOP 1-90", 236_000);
        h.line(id, "AUTOMATION SET 1 PARAMS {\"time\":\"00:00:20\"}", 236_000);
        assert_eq!(began(&mut h, 237, 265)[..1], [(260, "goals/b".into(), 0)]);
        assert!(errors(&h).iter().all(String::is_empty), "{:?}", errors(&h));
    }

    /// Requirements: RP-197.
    #[test]
    fn a_box_is_not_updated_when_the_game_of_today_soon_starts() {
        let (h, id) = automated(&[]);
        // the game starts at 10:05
        let mut h = h.with_clock(Box::new(|now| Stamp {
            ms: now,
            up: now,
            sure: true,
            text: format!("2026-12-20T{}:00.000+01:00", ["09:30", "09:40", "10:20", "10:40"][now as usize]),
        }));
        (h.game.gametime, h.game.matchdata) = crate::game::OVR;
        h.line(id, "MATCH GAME 1", 0);
        let mut page = crate::ovr::parse_events(include_str!("../tests/ovr/events-live-1.html")).unwrap();
        (page.period, page.clock) = (None, None);
        page.events.clear();
        h.feed_page(Source::Ovr, "1", page);
        h.update(json!({"state": "none"}), 0);
        let quiet: Vec<bool> =
            (0..4).map(|now| serde_json::from_str::<Value>(&h.line(id, "UPDATE", now).lines.last().unwrap().1).unwrap()["quiet"] == true).collect();
        assert_eq!(quiet, [true, false, false, true]);
    }

    /// Requirements: RP-201, RP-202 (#419).
    #[test]
    fn a_script_arms_a_transition_and_hears_it_and_its_own_songs_do_not_use_it() {
        let run = r#"ovdj.on("transition_armed", function(e) ovdj.log(e.kind, e.length) end)
            ovdj.on("pressed", function(e) if e.lane == "1-20" then ovdj.arm{kind = "crossfade", length = 2.5}; 
                ovdj.log("now", ovdj.transition().length)
                ovdj.after(5000, function() ovdj.play("1-60") end) end end)"#;
        let (mut h, id) = automated(&[run]);
        for l in ["LOADBG 1-20 pause/p", "LOADBG 1-60 goals/a", "PLAY 1-20"] {
            h.line(id, l, 0);
        }
        let all = logged(&h).join("; ");
        assert!(all.contains("crossfade 2.5") && all.contains("now 2.5"), "{all}");
        let fade = |o: &Out| o.audio.iter().find_map(|a| if let Audio::Start { fade_in, .. } = a { Some(*fade_in) } else { None });
        // its own play is a cut, a press uses what is armed
        assert_eq!(fade(&h.tick(5_000)), Some(0));
        h.line(id, "STOP 1-60", 6_000);
        h.line(id, "LOADBG 1-60 goals/a", 6_000);
        assert_eq!(fade(&h.line(id, "PLAY 1-60", 10_000)), Some(2_500));
    }

    /// Requirements: RP-159.
    #[test]
    fn the_scripts_hear_the_lanes_and_why_a_song_ends() {
        let on = |e: &str, say: &str| format!("ovdj.on(\"{e}\", function(e) ovdj.log(\"{e}\", {say}) end)");
        let all = [
            on("song_start", "e.lane, e.clip"),
            on("song_end", "e.lane, e.why"),
            on("lane_start", "e.lane"),
            on("lane_stop", "e.lane"),
            on("pressed", "e.lane"),
        ];
        let (mut h, id) = automated(&[&all.join(" ")]);
        let mut said = 0;
        let mut now = 0;
        let mut news = |h: &mut Hub, line: &str| {
            now += 1000;
            h.line(id, line, now);
            let all = logged(h);
            let new = all[said..].join("; ");
            said = all.len();
            new
        };
        news(&mut h, "LOADBG 1-20 pause/p");
        assert_eq!(news(&mut h, "PLAY 1-20"), "pressed 1-20; song_start 1-20 pause/p; lane_start 1-20");
        // the break music is covered, and comes back
        assert_eq!(news(&mut h, "PLAY 1-60 goals/a"), "song_start 1-60 goals/a; lane_stop 1-20; lane_start 1-60");
        assert_eq!(news(&mut h, "PLAY 1-60 goals/a"), "song_end 1-60 replaced; song_start 1-60 goals/a");
        assert_eq!(news(&mut h, "STOP 1-60"), "song_end 1-60 stopped; lane_stop 1-60; lane_start 1-20");
        // a lane that does not come back
        assert_eq!(news(&mut h, "PLAY 1-50 goals/a"), "song_start 1-50 goals/a; lane_stop 1-20; lane_start 1-50");
        assert_eq!(news(&mut h, "PLAY 1-60 goals/a"), "song_end 1-50 covered; song_start 1-60 goals/a; lane_stop 1-50; lane_start 1-60");
        // a preview is no part of the show
        assert_eq!(news(&mut h, "PLAY 2-10 goals/a PREVIEW"), "");
        assert_eq!(news(&mut h, "STOP 2-10"), "");
        h.tick(200_000);
        assert_eq!(logged(&h)[said..].join("; "), "song_end 1-60 finished; lane_stop 1-60; lane_start 1-20");
    }

    #[test]
    fn what_went_wrong_with_the_network_keeps_its_words_in_the_screens_language() {
        // #1049, RP-122
        let mut h = Hub::new(crate::script::standard(), Automation::boxed());
        let mut wrong = json!({"wifi": "own", "own": "OV DJ"});
        msg!("network.join", name = "Norrvik Arena").put("error", wrong.as_object_mut().unwrap());
        h.network(wrong.clone(), 0);
        assert_eq!(h.network["error_id"], "network.join");
        // the box tells of it once more, with no word of an error: nothing is news, and nothing is lost
        h.network(json!({"wifi": "own", "own": "OV DJ"}), 0);
        assert_eq!(h.network, wrong);
        // on its way again: no error, and no words of one
        h.network_to(Some("Norrvik Arena"), 0);
        assert_eq!((&h.network["error"], h.network.get("error_id"), h.network.get("error_values")), (&Value::Null, None, None));
    }

    /// Requirements: RP-159.
    #[test]
    fn the_scripts_hear_the_periods_the_clock_and_the_time() {
        let run = "ovdj.on(\"period_start\", function(e) ovdj.log(\"start\", e.period, e.overtime) end) \
             ovdj.on(\"period_end\", function(e) ovdj.log(\"end\", e.period, e.final) end) \
             ovdj.on(\"clock\", function(e) ovdj.log(e.clock, e.left) end) \
             ovdj.on(\"time\", function(e) ovdj.log(\"it is\", e.time) end)";
        let (mut h, id) = automated(&[run]);
        for l in ["PERIOD 1", "CLOCK 19:00", "CLOCK 20:00", "PERIOD 2", "PERIOD 3", "PERIOD 1"] {
            h.line(id, &format!("MATCH SET {l}"), 10);
        }
        assert_eq!(
            logged(&h),
            ["start 1 false", "19:00 60", "end 1 false", "20:00 0", "start 2 false", "end 2 false", "start 3 false"],
            "a period over by the clock ends once"
        );
        // another game, and a new one, are not what happens in this one
        h.line(id, "MATCH SET PERIOD 2 CLOCK 25:00", 20);
        let n = logged(&h).len();
        h.line(id, "SESSION NEW", 30);
        h.tick(59_000);
        assert_eq!(logged(&h)[n..], [""; 0]);
        h.tick(60_000);
        assert_eq!(logged(&h)[n..], ["it is 00:01"]);
    }

    /// A box with its Spotify logged out, and a device paired with it.
    fn box_with_a_device() -> (Hub, Id, String) {
        let (mut h, _) = hub();
        h.network(json!({"wifi": "own"}), 0);
        lend(&mut h, "out", None, false);
        let (id, token) = pair_on(&mut h, "Bench tablet");
        (h, id, token)
    }

    fn pair_on(h: &mut Hub, name: &str) -> (Id, String) {
        let id = h.connect_from(false);
        let pin = h.pin(0).0.unwrap();
        let out = h.line(id, &format!("PAIR {pin} \"{name}\""), 0);
        let token = serde_json::from_str::<Value>(lines(&out)[1]).unwrap()["token"].as_str().unwrap().to_string();
        h.line(id, &format!("HELLO {} \"{name}\" TOKEN {token}", crate::PROTOCOL), 0);
        (id, token)
    }

    fn lend(h: &mut Hub, state: &'static str, device: Option<&str>, keep: bool) -> Vec<JobOp> {
        let mut s = spotify::Status::off("");
        (s.state, s.device, s.keep, s.text) = (state, device.map(String::from), Some(keep), None);
        let at = h.at;
        ops(h.spotify_status(spotify_json(&s), at))
    }

    fn ops(out: Out) -> Vec<JobOp> {
        out.jobs.into_iter().map(|j| j.op).collect()
    }

    /// Requirements: SP-12, SP-22, SP-23.
    #[test]
    fn a_login_on_a_box_is_its_devices() {
        let (mut h, tablet, token) = box_with_a_device();
        let local = h.connect();
        let key = pair::login_key(&token);
        let name = || Some("Bench tablet".to_string());
        assert_eq!(ops(h.line(tablet, "STREAMING SPOTIFY LOGIN", 0)), [JobOp::Login(Some(("Bench tablet".into(), key.clone())))]);
        assert_eq!(ops(h.line(tablet, "STREAMING SPOTIFY CODE x", 0)), [JobOp::Code("x".into(), name())]);
        assert_eq!(ops(h.line(tablet, "STREAMING SPOTIFY KEEP ON", 0)), [JobOp::Keep(Some(("Bench tablet".into(), key.clone())), true)]);
        assert_eq!(ops(h.line(tablet, "STREAMING SPOTIFY KEEP off", 0)), [JobOp::Keep(Some(("Bench tablet".into(), key.clone())), false)]);
        assert!(!format!("{key:?}").contains(&token[..8]));
        // the box itself is nobody's device
        for l in ["STREAMING SPOTIFY LOGIN", "STREAMING SPOTIFY KEEP ON", "STREAMING SPOTIFY KEEP OFF"] {
            let out = h.line(local, l, 0);
            assert!(lines(&out)[0].starts_with("403 STREAMING ERROR ") && out.jobs.is_empty(), "{:?}", lines(&out));
        }
        let app = "4f1c0a7be2d94c58a3067d1be95f20ca";
        assert_eq!(ops(h.line(local, &format!("STREAMING SPOTIFY APP {app}"), 0)), [JobOp::App(app.into())]);
        assert!(lines(&h.line(local, "STREAMING SPOTIFY APP nonsense", 0))[0].starts_with("403 STREAMING ERROR that is not a Client ID"));
        for (l, code) in [("APP", "402"), ("APP a b", "403"), ("KEEP", "402"), ("KEEP maybe", "403")] {
            assert!(lines(&h.line(local, &format!("STREAMING SPOTIFY {l}"), 0))[0].starts_with(code), "{l}");
        }
        // a device that may only look
        let looks = h.connect_from(false);
        let pin = h.pin(0).0.unwrap();
        h.line(looks, &format!("PAIR {pin} Board READONLY"), 0);
        for l in ["LOGIN", "LOGOUT", "KEEP OFF", "APP x"] {
            assert_eq!(lines(&h.line(looks, &format!("STREAMING SPOTIFY {l}"), 0)), ["403 STREAMING ERROR only a DJ or an Admin may do that"], "{l}");
        }
        // no box: nothing to keep, and the login is nobody's
        let (mut h, id) = hub();
        spotify_ready(&mut h);
        assert!(lines(&h.line(id, "STREAMING SPOTIFY KEEP ON", 0))[0].starts_with("501 STREAMING FAILED Engine does not run on a portable kit"));
        assert_eq!(ops(h.line(id, "STREAMING SPOTIFY LOGIN", 0)), [JobOp::Login(None)]);
    }

    /// Requirements: SP-23, SP-25.
    #[test]
    fn a_kept_login_opens_with_its_device_and_goes_with_it() {
        let (mut h, tablet, token) = box_with_a_device();
        let (phone, _) = pair_on(&mut h, "Hall phone");
        let here = [JobOp::Here("Bench tablet".into(), pair::login_key(&token))];
        assert_eq!(lend(&mut h, "out", Some("Bench tablet"), true), here, "it is connected already");
        h.disconnect(tablet);
        lend(&mut h, "connecting", Some("Bench tablet"), true);
        assert_eq!(lend(&mut h, "out", Some("Bench tablet"), true), []);
        let back = h.connect_from(false);
        assert_eq!(ops(h.line(back, &format!("HELLO {} \"Bench tablet\" TOKEN {token}", crate::PROTOCOL), 0)), here);
        lend(&mut h, "ready", Some("Bench tablet"), true);
        // forgotten, or paired anew under its name
        assert_eq!(ops(h.line(phone, "UNPAIR \"Hall phone\"", 0)), [JobOp::Gone("Hall phone".into(), vec![])], "the edge knows whose it is");
        let is = pair::Hashed { rounds: 1, salt: "00".into(), hash: "11".into() };
        h.pairing.set_password(Some(is), None);
        let new = h.connect_by(false, false, true, "");
        let mut out = h.line(new, "PAIR PASSWORD x \"Bench tablet\"", 0);
        let out = h.spotify_done(out.jobs.remove(0), Done::Ok, 0);
        // the token it has now, and not the one before
        let has = h.pairing.tokens("Bench tablet");
        assert!(has.len() == 1 && has[0] != pair::login_key(&token).token);
        assert_eq!(ops(out), [JobOp::Gone("Bench tablet".into(), has)]);
        // kept for one that is not paired at all
        assert_eq!(lend(&mut h, "out", Some("Lobby laptop"), true), [JobOp::Gone("Lobby laptop".into(), vec![])]);
        // nobody is answered for these
        let job = Hub::of_itself(JobOp::Gone("x".into(), vec![]));
        assert!(h.spotify_done(job, Done::Ok, 0).lines.is_empty());
    }

    /// Requirements: SP-24, SP-25.
    #[test]
    fn a_login_that_is_not_kept_ends_after_some_hours() {
        const H: u64 = 3_600_000;
        let ids = |jobs: Vec<JobOp>| {
            jobs.into_iter().map(|j| if let JobOp::Over(m) = j { m.id().unwrap().to_string() } else { format!("{j:?}") }).collect::<Vec<_>>()
        };
        let (mut h, tablet, _) = box_with_a_device();
        lend(&mut h, "ready", Some("Bench tablet"), false);
        h.tick(0);
        assert_eq!(ids(ops(h.tick(6 * H - 1))), [""; 0]);
        assert_eq!(ids(ops(h.tick(6 * H))), ["spotify.left_idle"]);
        // its device is away, and a song of Spotify's plays: it plays to its end
        lend(&mut h, "out", None, false);
        h.tick(6 * H);
        lend(&mut h, "ready", Some("Bench tablet"), false);
        h.tick(6 * H);
        h.disconnect(tablet);
        let local = h.connect();
        let clip = "spotify:track:4uLU6hMCjMI75M1A2tKUQC";
        h.core.media.insert(clip.into(), ClipInfo { length: 5 * H, ..Default::default() });
        h.line(local, &format!("PLAY 1-20 {clip}"), 7 * H);
        assert_eq!(ids(ops(h.tick(11 * H))), [""; 0]);
        h.line(local, "STOP 1-20 MIX 0", 11 * H + 1);
        assert_eq!(ids(ops(h.tick(11 * H + 2))), ["spotify.left_away"]);
        // kept: for as long as it takes
        lend(&mut h, "ready", Some("Bench tablet"), true);
        h.tick(12 * H);
        assert_eq!(ids(ops(h.tick(1000 * H))), [""; 0]);
    }

    /// Requirements: RP-160.
    #[test]
    fn a_script_may_run_the_show_and_not_change_what_is_the_operators() {
        let (mut h, _) = hub();
        let mut out = Out::default();
        let mut r = Reach { hub: &mut h, out: &mut out };
        for l in [
            "SESSION NEW",
            "SESSION PRIVATE ON",
            "GAMETYPE GET",
            "LANE REMOVE 1-60",
            "LANE ADD 1-70 x",
            "PAIR",
            "UNPAIR x",
            "ADMIN x ON",
            "PLAYLOG",
            "NETWORK",
            "OUTPUTLEVEL MIC",
            "BYE",
            "HELLO 0.1 x",
            "SUBSCRIBE",
            "STREAMING SPOTIFY LOGOUT",
            "AUTOMATION",
            "MATCH GAME 1",
            "VENUE LIST",
            "REQ 1 STOP 1-20",
            "PLAY PFL goals/a",
        ] {
            assert!(r.send(l, &Led::new()).is_err_and(|e| e.starts_with("503") || e.starts_with("403")), "{l}: {:?}", r.send(l, &Led::new()));
        }
        assert_eq!(r.send("NONSENSE", &Led::new()), Err("400 ERROR".into()));
        assert_eq!(r.send("PLAY 1-99", &Led::new()), Err("401 PLAY ERROR there is no lane 1-99".into()));
        assert_eq!(r.send("MIXER 1 MASTERVOLUME", &Led::new()), Ok("1.0".into()));
        assert_eq!(r.send("LANE SET 1-20 LOOP ON", &Led::new()), Ok(String::new()));
    }

    /// Requirements: RP-164.
    #[test]
    fn a_lane_hands_over_to_the_one_that_is_said_for_this_once() {
        let (mut h, id) = hub();
        h.line(id, "LANE SET 1-60 THEN 1-10 MIX 1000", 0);
        for l in ["LOADBG 1-20 goals/a", "PLAY 1-60 goals/a"] {
            h.line(id, l, 0);
        }
        for (l, code) in [
            ("PLAY 1-60 THEN 1-60 MIX 0", "403"),
            ("PLAY 1-60 THEN 1-99 MIX 0", "401"),
            ("PLAY 1-60 THEN 1-20 MIX", "402"),
            ("PLAY 1-60 THEN 1-20", "402"),
            ("PLAY 1-60 THEN 1-50 MIX 0", "404"),
            ("PLAY 1-20 THEN 1-60 MIX 0", "403"),
        ] {
            assert!(lines(&h.line(id, l, 500))[0].starts_with(code), "{l}");
        }
        let out = h.line(id, "PLAY 1-60 THEN 1-20 MIX 3000", 1000);
        assert_eq!(lines(&out)[..2], ["202 PLAY OK", "101 HANDOVER"]);
        assert!(lines(&out)[2].contains("\"to\":\"1-20\",\"mix\":3000"));
        assert_eq!(h.core.running(1000).iter().map(|(a, _)| a.to_string()).collect::<Vec<_>>(), ["1-20"]);
        assert!(lines(&h.line(id, "INFO 1-60", 1000))[1].contains("\"then\":{\"lane\":\"1-10\",\"mix\":1000}"), "what is set stays");
    }

    /// Requirements: RP-165.
    #[test]
    fn a_plain_hand_over_is_written_with_the_lane_and_nowhere_else() {
        let (mut h, id) = hub();
        h.line(id, "LANE SET 1-60 THEN 1-20 MIX 4000", 0);
        let file = |h: &mut Hub| -> Value { serde_json::from_str(lines(&h.line(id, "GAMETYPE GET G", 0))[1]).unwrap() };
        let then = |v: &Value| v["lanes"].as_array().unwrap().iter().find(|l| l["lane"] == "1-60").unwrap()["then"].clone();
        let v = file(&mut h);
        assert_eq!((then(&v), v.get("automation")), (json!({"lane": "1-20", "mix": 4000}), None), "as before the automation");
        // off, or with a name, there is more to it than the lane can say
        h.line(id, "AUTOMATION SET 1 OFF", 0);
        let v = file(&mut h);
        assert_eq!((then(&v), v["automation"][0]["on"].clone()), (Value::Null, json!(false)));
        h.line(id, "AUTOMATION SET 1 ON NAME Fanfare", 0);
        let v = file(&mut h);
        assert_eq!((then(&v), v["automation"][0]["name"].clone()), (json!({"lane": "1-20", "mix": 4000}), json!("Fanfare")));
        // and loading it does not make two of them
        h.line(id, &format!("GAMETYPE LOAD {v}"), 0);
        assert_eq!(h.automation.json().as_array().unwrap().len(), 1);
        assert_eq!(file(&mut h), v);
        // the lane goes, and with it a plain one; the one with a name waits for it
        h.line(id, "LANE SET 1-50 THEN 1-20 MIX 0", 0);
        h.line(id, "LANE REMOVE 1-20", 0);
        let left = h.automation.json();
        assert_eq!((left.as_array().unwrap().len(), &left[0]["error_id"]), (1, &json!("automation.lane_gone")));
    }

    /// Requirements: RP-165.
    #[test]
    fn a_song_that_fails_hands_over_by_the_script() {
        let (mut h, id) = hub();
        h.core.media.insert("pause/p".into(), ClipInfo { length: 200_000, ..Default::default() });
        for l in ["LANE SET 1-60 THEN 1-20 MIX 4000", "LOADBG 1-20 pause/p", "PLAY 1-60 goals/a"] {
            h.line(id, l, 0);
        }
        let to = line::parse_addr("1-60").unwrap();
        assert!(lines(&h.failed(to, 100)).contains(&"101 HANDOVER"));
        assert_eq!(h.core.running(100).iter().map(|(a, _)| a.to_string()).collect::<Vec<_>>(), ["1-20"]);
        assert_eq!(logged(&h), ["PLAY 1-60 THEN 1-20 MIX 4000"]);
    }

    /// Requirements: RP-216. A site that once says nothing of a game that has begun does not take it back (#613): no screen and no script
    /// hears of it. When it goes on saying so the game was started over.
    #[test]
    fn one_empty_answer_does_not_take_a_game_back() {
        use crate::game::{BLANKS, FAILS};
        use crate::{genius, profixio};
        let of = profixio::parse_match(include_str!("../tests/feed/profixio-match.html")).unwrap();
        // as the site has it, and the same with no events
        let both = |json: &str, events: &str| {
            let mut v: Value = serde_json::from_str(json).unwrap();
            assert!(!v[events].as_array().unwrap().is_empty());
            v[events] = json!([]);
            [json.to_string(), v.to_string()]
        };
        let hand = both(include_str!("../tests/feed/profixio-live.json"), "events").map(|j| profixio::parse_game(&j, &of, 0).unwrap().0);
        let basket = both(include_str!("../tests/feed/genius-live-2.json"), "pbp").map(|j| genius::parse_game(&j).unwrap().0);
        for (site, [page, empty]) in [(Source::Profixio, hand), (Source::Genius, basket)] {
            let mut h = hub().0;
            h.game.poller = true;
            h.game.start_on(site);
            (h.game.gametime, h.game.matchdata, h.game.game) = (Some(site.into()), Some(site), Some("1".into()));
            h.feed_page(site, "1", page.clone());
            let was = h.game.json();
            assert!(!was["events"].as_array().unwrap().is_empty() && was["period"] != 0, "{was}");
            // twice, so that it is seen that the count begins again
            for _ in 0..2 {
                for _ in 1..FAILS {
                    assert!(h.feed_page(site, "1", empty.clone()).lines.is_empty());
                }
                assert_eq!(h.game.json(), was);
                assert!(h.feed_page(site, "1", page.clone()).lines.is_empty(), "nothing is new");
            }
            for _ in 1..BLANKS {
                h.feed_page(site, "1", empty.clone());
            }
            assert_eq!((&h.game.json()["events"], &h.game.json()["connected"]), (&was["events"], &json!(false)));
            h.feed_page(site, "1", empty);
            assert_eq!((&h.game.json()["period"], &h.game.json()["events"], &h.game.json()["connected"]), (&json!(0), &json!([]), &json!(true)));
            assert!(!h.follows().begun, "it is believed");
        }
    }

    /// Requirements: RP-216. Nor does it when the engine was started again in the game (#629): the scripts would take every goal so far
    /// for a new one at the next good answer.
    #[test]
    fn an_empty_answer_after_a_restart_does_not_take_a_game_back() {
        let page = crate::genius::parse_game(include_str!("../tests/feed/genius-live-2.json")).unwrap().0;
        let mut h = hub().0;
        h.game.poller = true;
        h.game.start_on(Source::Genius);
        (h.game.gametime, h.game.matchdata) = (Some(Source::Genius.into()), Some(Source::Genius));
        h.game.game = Some("1".into());
        let state = |h: &mut Hub| serde_json::from_str::<state::State>(&h.state_json()).unwrap();
        assert!(!state(&mut h).begun);
        // before the game: the teams, from the list
        h.feed_page(Source::Genius, "1", feed::Page { period: Some(0), ..Default::default() });
        assert!(!h.follows().begun);
        h.feed_page(Source::Genius, "1", page.clone());
        let st = state(&mut h);
        assert!(st.begun);
        let mut again = hub().0;
        again.game.poller = true;
        again.restore(st);
        assert!(again.follows().begun, "a 403 is an error for the one who reads");
        again.feed_page(Source::Genius, "1", feed::Page { period: Some(0), ..Default::default() });
        assert_eq!(again.game.json()["connected"], false);
        again.feed_page(Source::Genius, "1", page);
        assert_eq!((again.seen.goals, again.game.json()["connected"].clone()), (again.game.time.score, json!(true)));
        // another game has not
        again.game.apply(&crate::line::MatchOp::Game(Some("2".into()))).unwrap();
        assert!(!state(&mut again).begun);
    }

    /// Requirements: RP-33, RP-216, RP-50. A game followed is on the screens after a restart as it was before, while its site does not
    /// answer (#658), without its players; and nothing of it is news when the site does.
    #[test]
    fn a_game_followed_is_back_before_its_site_answers() {
        use crate::{genius, profixio};
        let of = profixio::parse_match(include_str!("../tests/feed/profixio-match.html")).unwrap();
        let hand = profixio::parse_game(include_str!("../tests/feed/profixio-live.json"), &of, 0).unwrap().0;
        let basket = genius::parse_game(include_str!("../tests/feed/genius-live-2.json")).unwrap().0;
        let hockey = crate::ovr::parse_events(include_str!("../tests/ovr/events-live-1.html")).unwrap();
        for (site, page) in [(Source::Profixio, hand), (Source::Genius, basket), (Source::Ovr, hockey)] {
            let mut h = hub().0;
            h.game.poller = true;
            h.game.start_on(site);
            (h.game.gametime, h.game.matchdata) = (Some(site.into()), Some(site));
            h.game.game = Some("1".into());
            h.feed_page(site, "1", page.clone());
            let was = h.game.json();
            assert!(was["home"]["name"].is_string() && was["clock"].is_string(), "{was}");
            let json = h.state_json();
            for e in &page.events {
                let said = e.json();
                for who in ["scorer", "player"] {
                    if let Some(name) = said["details"][who]["name"].as_str() {
                        assert!(!json.contains(name), "a player's name in the state");
                    }
                }
            }
            let mut again = hub().0;
            again.game.poller = true;
            again.restore(serde_json::from_str(&json).unwrap());
            let is = again.game.json();
            for key in ["score", "period", "clock", "left", "span", "final", "home", "away", "timeouts"] {
                assert_eq!(is[key], was[key], "{key} of {site:?}");
            }
            assert_eq!((&is["connected"], &is["gametime"]["state"], &is["events"]), (&json!(false), &json!("stale"), &json!([])));
            // and after one more restart without an answer
            let mut third = hub().0;
            third.restore(serde_json::from_str(&again.state_json()).unwrap());
            assert_eq!((&third.game.json()["score"], &third.game.json()["home"]), (&was["score"], &was["home"]));
            again.feed_page(site, "1", page.clone());
            assert_eq!((again.game.json()["connected"].clone(), again.game.json()["events"].clone()), (json!(true), was["events"].clone()));
            // the site is turned off, and the clock goes on by hand: in the same period, after a restart and in another game too (#870)
            for more in ["MATCH GAMETIME OFF", "MATCH GAME 2"] {
                let me = again.connect();
                again.line(me, more, 1);
                let mut by_hand = hub().0;
                by_hand.restore(serde_json::from_str(&again.state_json()).unwrap());
                let me = by_hand.connect();
                // one that is over would begin again, as it should by hand
                if was["left"] != "00:00" {
                    by_hand.line(me, "MATCH SET RUN ON", 1);
                }
                for g in [&again.game, &by_hand.game] {
                    let is = g.json();
                    assert_eq!((&is["clock"], &is["left"], &is["span"]), (&was["clock"], &was["left"], &was["span"]), "{site:?} after {more}");
                }
            }
            let me = again.connect();
            for l in ["MATCH GAME 1".to_string(), format!("MATCH GAMETIME {}", serde_json::to_value(site).unwrap().as_str().unwrap().to_uppercase())]
            {
                again.line(me, &l, 1);
            }
            again.feed_page(site, "1", page.clone());
            // set by hand since: that is what comes back; and another game has nothing of this one
            let me = again.connect();
            again.line(me, "MATCH SET HOME 99", 1);
            let mut set = hub().0;
            set.restore(serde_json::from_str(&again.state_json()).unwrap());
            assert_eq!(set.game.time.score.0, 99);
            set.game.apply(&crate::line::MatchOp::Game(Some("2".into()))).unwrap();
            assert_eq!((&set.game.json()["home"], &set.game.json()["score"]["home"]), (&Value::Null, &json!(0)));
        }
    }

    /// Requirements: RP-216. The site does not answer, and the clock is put right by hand: another format then has its own periods, after a restart
    /// too, and one that nobody touched is still the site's (#999).
    #[test]
    fn a_clock_by_hand_is_by_hand_after_a_restart_too() {
        use crate::feed::Page;
        for (by_hand, answers_since, left) in [(true, false, "27:00"), (false, false, "22:00"), (true, true, "22:00")] {
            let page = Page { period: Some(2), regular: 2, clock: Some("28:00".into()), total: true, span: Some((1500, 1500)), ..Page::default() };
            let silent = |h: &mut Hub| (0..10).for_each(|_| drop(h.game.failed(Source::Ovr, "1")));
            let mut h = hub().0;
            h.game.poller = true;
            h.game.start_on(Source::Ovr);
            (h.game.gametime, h.game.game) = (Some(Source::Ovr.into()), Some("1".into()));
            h.feed_page(Source::Ovr, "1", page.clone());
            silent(&mut h);
            let me = h.connect();
            if by_hand {
                h.line(me, "MATCH SET CLOCK 29:00", 1);
            }
            h.state_json(); // as it is saved meanwhile
            if answers_since {
                h.feed_page(Source::Ovr, "1", page);
            }
            let mut again = hub().0;
            again.game.poller = true;
            again.restore(serde_json::from_str(&h.state_json()).unwrap());
            for h in [&mut h, &mut again] {
                silent(h);
                let me = h.connect();
                h.line(me, r#"MATCH FORMAT SAVE "2x28" PERIODS 2 LENGTH 28:00"#, 1);
                assert_eq!((&h.game.json()["format"]["name"], &h.game.json()["left"]), (&json!("2x28"), &json!(left)));
            }
        }
    }

    /// Requirements: RP-216. What the scripts hear of handball and basketball, by number and never by name; and of a game followed
    /// from the middle, only what happens from then on.
    #[test]
    fn scripts_hear_the_other_sports() {
        use crate::{genius, profixio};
        let of = profixio::parse_match(include_str!("../tests/feed/profixio-match.html")).unwrap();
        let hand = |json: &str| profixio::parse_game(json, &of, 0).unwrap().0;
        let (live, last) = (hand(include_str!("../tests/feed/profixio-live.json")), hand(include_str!("../tests/feed/profixio-final.json")));
        let basket = |json: &str| genius::parse_game(json).unwrap().0;
        let (one, two) = (basket(include_str!("../tests/feed/genius-live-1.json")), basket(include_str!("../tests/feed/genius-live-2.json")));
        for (site, pages) in [(Source::Profixio, [live, last]), (Source::Genius, [one, two])] {
            let mut h = hub().0;
            (h.game.gametime, h.game.poller) = (Some(site.into()), true);
            h.game.start_on(site);
            h.game.game = Some("1".into());
            let [first, then] = pages;
            h.feed_page(site, "1", first);
            assert_eq!(h.seen.goals, h.game.time.score);
            let was = (h.seen.timeouts, h.seen.fouls, h.seen.penalties);
            h.feed_page(Source::Ovr, "1", feed::Page::default());
            assert_eq!(h.seen.goals, h.game.time.score, "a page of another site is not this game's");
            h.feed_page(site, "1", then);
            assert_eq!(h.seen.goals, h.game.time.score);
            match site {
                Source::Profixio => {
                    assert_eq!((was.0, was.2), ((0, 1), (2, 2)));
                    assert_eq!((h.seen.timeouts, h.seen.penalties, h.seen.ended), ((2, 3), (4, 4), true));
                    // from the site, whose regular periods are two; the format here has three
                    assert_eq!(h.game.time.period, 2);
                }
                _ => {
                    assert!(h.seen.fouls.0 > was.1.0 && h.seen.fouls.1 > was.1.1, "{was:?} {:?}", h.seen.fouls);
                    assert_eq!(h.game.scored(false, 3).map(|g| g.0), Some(3));
                }
            }
        }
    }

    /// Requirements: RP-159, RP-216. A penalty or a foul that the table enters after one with a later game time is the one that the
    /// scripts hear (#689): on all three sites, also where the ids move, and when another is corrected in the same answer.
    #[test]
    fn scripts_hear_of_whom_a_late_penalty_is() {
        use crate::{genius, profixio};
        let of = profixio::parse_match(include_str!("../tests/feed/profixio-match.html")).unwrap();
        let hand = profixio::parse_game(include_str!("../tests/feed/profixio-live.json"), &of, 0).unwrap().0;
        let basket = genius::parse_game(include_str!("../tests/feed/genius-live-2.json")).unwrap().0;
        let hockey = crate::ovr::parse_events(include_str!("../tests/ovr/events-live-1.html")).unwrap();
        let heard = |site: Source, pages: &[&feed::Page]| {
            let mut h = hub().0;
            h.game.poller = true;
            h.game.start_on(site);
            (h.game.gametime, h.game.matchdata) = (Some(site.into()), Some(site));
            h.game.game = Some("1".into());
            h.automating = true; // as if a script were to hear it
            for p in pages {
                h.feed_page(site, "1", (*p).clone());
            }
            let all = h.happened.iter().filter(|(e, ..)| ["penalty", "foul"].contains(e));
            all.map(|(e, b, _)| format!("{e} {} {}", b["side"].as_str().unwrap(), b["number"]).replace('"', "")).collect::<Vec<_>>()
        };
        // each of them, as if it were entered last
        for (site, page) in [(Source::Profixio, &hand), (Source::Genius, &basket), (Source::Ovr, &hockey)] {
            let mut n = 0;
            for (i, e) in page.events.iter().enumerate() {
                let (feed::Kind::Penalty { player, .. } | feed::Kind::Foul { player, .. }) = &e.kind else { continue };
                let mut before = page.clone();
                before.events.remove(i);
                let side = if page.home.as_ref().unwrap().code == e.team { "home" } else { "away" };
                let want = format!("{} {side} {}", e.kind.name(), player.as_ref().map_or("null".into(), |p| p.number.to_string()));
                assert_eq!(heard(site, &[&before, page, page, &before, page]), [want], "{site:?} {}", e.id);
                n += 1;
            }
            assert!(n > 1, "{site:?}");
        }
        let at = |page: &feed::Page, number: u32| {
            let on = |e: &feed::Event| matches!(&e.kind, feed::Kind::Penalty { player: Some(p), .. } if p.number == number);
            page.events.iter().position(on).unwrap()
        };
        // OVR has two of a team at the same second, and the late one comes first: it takes the other's id
        let i = at(&hockey, 5);
        let mut two = hockey.clone();
        let mut late = two.events[i].clone();
        two.events[i].id += "-2";
        let feed::Kind::Penalty { player: Some(p), .. } = &mut late.kind else { unreachable!() };
        p.number = 77;
        two.events.insert(i, late);
        assert_eq!(heard(Source::Ovr, &[&hockey, &two]), ["penalty home 77"]);
        // the number of one is put right in the answer that has another
        let (mut was, i) = (hand.clone(), at(&hand, 43));
        let feed::Kind::Penalty { player: Some(p), .. } = &mut was.events[i].kind else { unreachable!() };
        p.number = 44;
        assert_eq!(heard(Source::Profixio, &[&was, &hand]), Vec::<String>::new(), "put right is not new");
        was.events.remove(at(&hand, 8));
        assert_eq!(heard(Source::Profixio, &[&was, &hand]), ["penalty home 8"]);
    }

    /// Another device pairs, by the PIN for that role.
    fn joins(h: &mut Hub, name: &str, role: Role) -> Id {
        let id = h.connect_by(false, false, false, name);
        let pin = if role == Role::Admin { h.pin(0).0 } else { h.pairing.pin_as(role, None, 0).0 }.unwrap();
        let out = h.line(id, &format!("PAIR {pin} {name}"), 0);
        assert_eq!(json_of(&out)["role"], role.as_str(), "{name}");
        id
    }

    /// A box, with its Admin: a device that a PIN let in over the encrypted port of OV DJ Desktop, and what it was answered.
    fn boxed() -> (Hub, Id, Value) {
        let mut h = Hub::new(crate::script::standard(), crate::automation::Automation::boxed()).with_pairing(Pairing::fixed().by_way());
        let id = h.connect_by(false, true, true, "");
        let pin = h.pin(0).0.unwrap();
        let out = h.line(id, &format!("PAIR {pin} Laptop"), 0);
        let v = serde_json::from_str(lines(&out)[1]).unwrap();
        (h, id, v)
    }

    fn json_of(out: &Out) -> Value {
        serde_json::from_str(lines(out)[1]).unwrap()
    }

    /// The hub asks for the slow work, and here it is done.
    fn worked(h: &mut Hub, mut out: Out, done: Done) -> Vec<String> {
        assert!(lines(&out).is_empty() && out.jobs.len() == 1, "{:?}", lines(&out));
        lines(&h.spotify_done(out.jobs.remove(0), done, 0)).into_iter().map(String::from).collect()
    }

    /// Requirements: RP-238.
    #[test]
    fn a_device_is_told_what_is_left_and_is_forgotten_when_it_is_over() {
        let (mut h, laptop, paired) = boxed();
        assert!(paired["role"] == "admin" && paired.get("left").is_some_and(Value::is_null), "{paired}");
        let watch = h.connect();
        h.line(watch, "SUBSCRIBE STATE", 0);
        let (phone, board) = (joins(&mut h, "Phone", Role::Volunteer), joins(&mut h, "Board", Role::Viewer));
        // only an Admin keeps somebody
        for id in [phone, board] {
            assert_eq!(lines(&h.line(id, "KEEP Phone ON", 0))[0], "403 KEEP ERROR only an Admin may do that");
        }
        let out = h.line(laptop, "KEEP Board ON", 0);
        assert_eq!(lines(&out)[..2], ["202 KEEP OK", "101 KEEP"]);
        assert!(lines(&out)[2].contains(r#""name":"Board","left":null"#));
        assert_eq!(lines(&h.line(laptop, "KEEP Laptop OFF", 0))[0], "403 KEEP ERROR a DJ and an Admin always stay");
        assert_eq!(lines(&h.line(laptop, "KEEP Nobody ON", 0))[0], "404 KEEP ERROR no device called Nobody is paired");
        let six = pair::LEASE_S * 1000;
        let out = h.line(watch, "PAIRED", six);
        let all: Vec<Value> = lines(&out).iter().filter_map(|l| serde_json::from_str(l).ok()).collect();
        assert_eq!((&all[0]["left"], &all[0]["way"]), (&Value::Null, &json!("pin")));
        assert_eq!((&all[1]["left"], &all[1]["connected"]), (&json!(0), &json!(true)), "in use it stays");
        h.disconnect(phone);
        h.disconnect(board);
        let out = h.tick(six + pair::AWAY_MS);
        let told: Vec<_> = out.lines.iter().filter(|(i, _)| *i == watch).map(|(_, l)| l.as_str()).collect();
        assert_eq!(told[0], "101 UNPAIRED");
        assert!(told[1].contains(r#""name":"Phone","why":"time""#), "{told:?}");
        assert_eq!(h.pairing.screens().len(), 2);
    }

    /// Requirements: RP-238, RP-240.
    #[test]
    fn a_dj_stays_as_an_admin_does() {
        let (mut h, admin, _) = boxed();
        joins(&mut h, "Dj", Role::Dj);
        assert_eq!(lines(&h.line(admin, "KEEP Dj OFF", 0)), ["403 KEEP ERROR a DJ and an Admin always stay"]);
        assert_eq!(h.pairing.left("Dj", false), None);
    }

    /// Requirements: RP-240.
    #[test]
    fn a_role_counts_at_once_and_what_was_answered_before_is_not_told_again() {
        let (mut h, admin, paired) = boxed();
        let tablet = joins(&mut h, "Tablet", Role::Dj);
        h.line(tablet, "HELLO 0.1 Tablet", 0);
        h.line(tablet, "SUBSCRIBE STATE HEALTH", 0);
        h.line(admin, "ROLE Tablet ADMIN", 0);
        let pin = json_of(&h.line(tablet, "REQ 8 PAIR", 0))["pin"].as_str().unwrap().to_string();
        assert!(lines(&h.line(tablet, "REQ 8 PAIR", 0))[1].contains(&pin), "sent again: the same answer");
        let out = h.line(admin, "ROLE Tablet VOLUNTEER", 0);
        let told: Vec<_> = out.lines.iter().filter(|(i, _)| *i == tablet).map(|(_, l)| l.as_str()).collect();
        assert!(told[0] == "101 ROLE" && told[1].contains(r#""name":"Tablet","role":"volunteer""#) && told[2] == "101 ADMIN", "{told:?}");
        for l in ["REQ 8 PAIR", "REQ 8 PING"] {
            assert!(!lines(&h.line(tablet, l, 0)).iter().any(|l| l.contains(&pin)), "{l}");
        }
        assert_eq!(lines(&h.line(tablet, "REQ 9 CUE 1-60 1", 0)), ["RES 9 403 CUE ERROR only a DJ or an Admin may do that"]);
        assert!(!h.clients[&tablet].topics.contains(&Topic::Health));
        // it may have been an Admin's: gone with that
        assert_eq!(h.pairing.pin(0).0, Some(pin), "the box's own PIN is as it was");
        h.line(admin, "ROLE Tablet VIEWER", 0);
        assert_eq!(lines(&h.line(tablet, "PLAY 1-60", 0)), ["403 PLAY ERROR this device may only look"]);
        // the same with the ID of the message, for a screen with words of its own
        h.line(tablet, "MESSAGES IDS", 0);
        assert!(lines(&h.line(tablet, "SESSION NEW", 0))[0].starts_with(r#"403 SESSION ERROR {"id":"refused.role.dj""#));
        // it comes back as what it is now
        let v = json_of(&h.line(admin, &format!("HELLO 0.1 Laptop TOKEN {}", paired["token"].as_str().unwrap()), 0));
        assert_eq!((&v["role"], &v["access"], &v["admin"]), (&json!("admin"), &json!("full"), &json!(true)));
        let v = json_of(&h.line(tablet, "HELLO 0.1 Tablet", 0));
        assert_eq!((&v["role"], &v["access"], v.get("admin")), (&json!("viewer"), &json!("readonly"), None));
        // forgotten: nothing more, on the connection that is still there
        h.line(admin, "UNPAIR Tablet", 0);
        assert!(lines(&h.line(tablet, "INFO", 0)).is_empty(), "the connection of one that is forgotten does nothing more");
        assert_eq!(lines(&h.line(admin, "ROLE Tablet DJ", 0)), ["404 ROLE ERROR no device called Tablet is paired"]);
    }

    /// Requirements: RP-240.
    #[test]
    fn there_is_an_admin_left_whatever_they_do_to_each_other() {
        let (mut h, a, _) = boxed();
        let b = joins(&mut h, "B", Role::Dj);
        const NO: &str = "ERROR this is the only Admin: make another device an Admin first";
        for l in ["ROLE Laptop DJ", "ROLE Laptop VIEWER", "ADMIN Laptop OFF", "UNPAIR Laptop"] {
            let name = l.split(' ').next().unwrap();
            assert_eq!(lines(&h.line(a, l, 0)), [format!("403 {name} {NO}")], "{l}");
        }
        h.line(a, "ROLE B ADMIN", 0);
        // both at once: the first counts
        assert_eq!(lines(&h.line(a, "ROLE B DJ", 0))[0], "202 ROLE OK");
        assert_eq!(lines(&h.line(b, "ROLE Laptop DJ", 0)), ["403 ROLE ERROR only an Admin may do that"]);
        h.line(a, "ROLE B ADMIN", 0);
        assert_eq!(lines(&h.line(b, "UNPAIR Laptop", 0))[0], "202 UNPAIR OK");
        // what it still sends is not done, or a PIN would be spent on a connection that is being closed
        let pin = h.pin(0).0.expect("open");
        for l in ["UNPAIR B".to_string(), "PING".into(), format!("PAIR {pin} Laptop")] {
            assert!(h.line(a, &l, 0).lines.iter().all(|(to, _)| *to != a), "{l}");
        }
        assert_eq!(h.pin(0).0, Some(pin));
        assert!(h.pairing.last_admin("B"));
        // the words from before: OFF makes nobody more than they are
        joins(&mut h, "Phone", Role::Viewer);
        assert_eq!(lines(&h.line(b, "ADMIN Phone OFF", 0)), ["202 ADMIN OK"]);
        assert_eq!(h.pairing.screens().iter().find(|s| s.name == "Phone").unwrap().role, Role::Viewer);
        // the engine's own machine is an Admin itself
        let own = h.connect();
        assert_eq!(lines(&h.line(own, "UNPAIR B", 0))[0], "202 UNPAIR OK");
    }

    /// Requirements: RP-29, RP-240.
    #[test]
    fn a_paired_device_has_its_own_name_and_no_other() {
        let (mut h, admin, _) = boxed();
        let own = h.connect();
        h.line(own, "HELLO 0.1 Desk", 0);
        let pin = json_of(&h.line(own, "REQ 8 PAIR", 0))["pin"].as_str().unwrap().to_string();
        h.line(admin, "HELLO 0.1 Laptop", 0);
        let board = joins(&mut h, "Board", Role::Viewer);
        for name in ["Desk", "Laptop", "board", "Nobody"] {
            let out = h.line(board, &format!("HELLO 0.1 {name}"), 0);
            assert!(out.close.is_empty() && lines(&out) == ["503 HELLO FAILED"], "{name}");
        }
        // one that pairs under the name of the engine's own screen does not throw it out either, nor has its answers
        let desk = joins(&mut h, "Desk", Role::Volunteer);
        assert!(h.line(desk, "HELLO 0.1 Desk", 0).close.is_empty());
        assert_eq!(lines(&h.line(desk, "REQ 8 PING", 0)), ["RES 8 201 PING OK", "PONG"]);
        assert!(lines(&h.line(own, "REQ 8 PAIR", 0))[1].contains(&pin));
    }

    /// Requirements: RP-240.
    #[test]
    fn a_volunteer_stops_only_what_a_volunteer_started() {
        let (mut h, _, _) = boxed();
        for c in ["goals/a", "goals/b"] {
            h.core.media.insert(c.into(), ClipInfo { length: 60_000, ..Default::default() });
        }
        let (dj, one, two) = (joins(&mut h, "Dj", Role::Dj), joins(&mut h, "One", Role::Volunteer), joins(&mut h, "Two", Role::Volunteer));
        const NO: [&str; 1] = ["403 STOP ERROR a Volunteer stops only what a Volunteer started"];
        h.line(dj, "LOADBG 1-60 goals/a", 0);
        h.line(dj, "PLAY 1-60", 0);
        assert_eq!(lines(&h.line(one, "STOP 1-60 MIX 800", 1)), NO);
        // in a lane where nothing plays there is nothing to refuse
        assert!(lines(&h.line(one, "STOP 1-40", 1))[0].starts_with("202"));
        h.line(dj, "STOP 1-60 MIX 0", 2);
        h.line(dj, "LOADBG 1-60 goals/a", 3);
        assert_eq!(lines(&h.line(one, "PLAY 1-60", 4)), ["202 PLAY OK"]);
        assert_eq!(lines(&h.line(two, "STOP 1-60 MIX 0", 5)), ["202 STOP OK"], "another Volunteer's too");
        // the DJ plays over it: the DJ's
        h.line(dj, "LOADBG 1-60 goals/a", 6);
        h.line(one, "PLAY 1-60", 7);
        h.line(dj, "PLAY 1-60 goals/b", 8);
        assert_eq!(lines(&h.line(one, "STOP 1-60", 9)), NO);
        // no song of its own choice, but for that of who scored
        let (own, scorer) = ("PLAY 1-60 goals/b", "PLAY 1-60 goals/b ONCE");
        for l in [own, scorer] {
            assert_eq!(lines(&h.line(one, l, 10)), ["403 PLAY ERROR only a DJ or an Admin may do that"], "{l}");
        }
        let out = h.line(dj, r#"AUTOMATION ADD goal-song PARAMS {"home":"1-60","away":"1-50","home_players":[{"number":9,"clip":"goals/b"}]}"#, 11);
        assert!(lines(&out)[0].starts_with("201"), "{:?}", lines(&out));
        assert_eq!(lines(&h.line(one, "PLAY 1-60 goals/a ONCE", 12)), ["403 PLAY ERROR only a DJ or an Admin may do that"]);
        assert_eq!(lines(&h.line(one, "PLAY 1-50 goals/b ONCE", 12)), ["403 PLAY ERROR only a DJ or an Admin may do that"], "of the other side");
        assert_eq!(lines(&h.line(one, own, 12)), ["403 PLAY ERROR only a DJ or an Admin may do that"]);
        assert_eq!(lines(&h.line(one, scorer, 12)), ["202 PLAY OK"]);
        assert_eq!(lines(&h.line(one, "STOP 1-60 MIX 0", 13)), ["202 STOP OK"]);
    }

    /// Requirements: RP-240, RP-106. A Spotify song takes the place of other music only when it sounds (#418).
    #[test]
    fn a_volunteer_may_stop_their_own_song_that_was_waited_for_and_not_the_djs() {
        const SONG: &str = "spotify:track:4PTG3Z6ehGkBFwjybzWkR8";
        const NO: [&str; 1] = ["403 STOP ERROR a Volunteer stops only what a Volunteer started"];
        let (mut h, _, _) = boxed();
        h.core.slow = Some(|_| true);
        for c in ["goals/a", SONG] {
            h.core.media.insert(c.into(), ClipInfo { length: 60_000, ..Default::default() });
        }
        let (dj, one) = (joins(&mut h, "Dj", Role::Dj), joins(&mut h, "One", Role::Volunteer));
        let cue = format!("LOADBG 1-60 {SONG}");
        let on_its_way = |h: &mut Hub, who: Id, t: u64| {
            h.line(dj, "STOP 1-60 MIX 0", t);
            h.line(dj, "PLAY 1-20 goals/a", t);
            h.line(dj, &cue, t);
            assert_eq!(lines(&h.line(who, "PLAY 1-60", t)), ["202 PLAY OK"]);
            assert!(h.core.coming.is_some() && !h.core.busy(Addr { channel: 1, layer: Some(60) }));
        };
        // the Volunteer's, when it sounds at last, and while it is waited for
        on_its_way(&mut h, one, 0);
        h.tick(2_000);
        h.sounds(Addr { channel: 1, layer: Some(60) }, SONG, 2_100);
        h.tick(4_000);
        assert_eq!(lines(&h.line(one, "STOP 1-60 MIX 0", 4_100)), ["202 STOP OK"]);
        on_its_way(&mut h, one, 5_000);
        h.tick(6_000);
        assert_eq!(lines(&h.line(one, "STOP 1-60", 6_100)), ["202 STOP OK"]);
        assert!(h.core.coming.is_none());
        // the DJ's is called off by nobody else, and is not a Volunteer's for having pressed too
        on_its_way(&mut h, dj, 10_000);
        assert_eq!(lines(&h.line(one, "STOP 1-60", 10_100)), NO);
        h.line(one, "PLAY 1-60", 10_200);
        assert_eq!(lines(&h.line(one, "STOP 1-60", 10_300)), NO);
        assert!(h.core.coming.is_some());
        h.sounds(Addr { channel: 1, layer: Some(60) }, SONG, 10_400);
        assert_eq!(lines(&h.line(one, "STOP 1-60", 10_500)), NO);
        // one that the Volunteer pressed and the DJ too is the DJ's
        on_its_way(&mut h, one, 20_000);
        h.line(dj, "PLAY 1-60", 20_100);
        assert_eq!(lines(&h.line(one, "STOP 1-60", 20_200)), NO);
    }

    /// Requirements: RP-240.
    #[test]
    fn a_volunteer_stops_no_song_that_is_held_and_nothing_in_the_headphones() {
        const NO: [&str; 1] = ["403 STOP ERROR a Volunteer stops only what a Volunteer started"];
        let (mut h, _, _) = boxed();
        h.core.media.insert("goals/a".into(), ClipInfo { length: 60_000, ..Default::default() });
        let (dj, one) = (joins(&mut h, "Dj", Role::Dj), joins(&mut h, "One", Role::Volunteer));
        let lane = Addr { channel: 1, layer: Some(60) };
        h.line(dj, "LANE SET 1-60 HOLD ON", 0);
        h.line(dj, "PLAY 1-60 goals/a", 0);
        h.line(dj, "STOP 1-60 MIX 0", 5_000);
        h.tick(6_000);
        assert!(h.core.held(lane));
        assert_eq!(lines(&h.line(one, "STOP 1-60", 6_100)), NO);
        assert!(h.core.held(lane), "its place is there still");
        // nothing plays there, and it is not theirs all the same
        assert_eq!(lines(&h.line(one, "STOP PFL", 6_200)), NO);
        // what comes back when a Volunteer's song is stopped is the DJ's as before
        h.line(dj, "PLAY 1-20 goals/a", 7_000);
        h.line(one, "PLAY 1-60", 8_000);
        assert_eq!(lines(&h.line(one, "STOP 1-60 MIX 0", 9_000)), ["202 STOP OK"]);
        h.tick(10_000);
        assert!(h.core.busy(Addr { channel: 1, layer: Some(20) }));
        assert_eq!(lines(&h.line(one, "STOP 1-20", 10_100)), NO);
    }

    /// Requirements: RP-240.
    #[test]
    fn a_dj_who_presses_a_volunteers_song_that_plays_takes_it_over() {
        let (mut h, _, _) = boxed();
        h.core.media.insert("goals/a".into(), ClipInfo { length: 60_000, ..Default::default() });
        let (dj, one) = (joins(&mut h, "Dj", Role::Dj), joins(&mut h, "One", Role::Volunteer));
        h.core.media.insert("goals/b".into(), ClipInfo { length: 60_000, ..Default::default() });
        for l in ["LANE SET 1-60 LOOP ON", "LOADBG 1-60 goals/a", "LOADBG 1-60 goals/b"] {
            assert!(lines(&h.line(dj, l, 0))[0].starts_with("202"), "{l}");
        }
        assert_eq!(lines(&h.line(one, "PLAY 1-60", 100)), ["202 PLAY OK"]);
        assert_eq!(lines(&h.line(dj, "PLAY 1-60", 1_000)), ["202 PLAY OK"]);
        // a Volunteer's press of it after that gives it back to nobody
        h.line(one, "PLAY 1-60", 1_500);
        assert_eq!(lines(&h.line(one, "STOP 1-60", 2_000)), ["403 STOP ERROR a Volunteer stops only what a Volunteer started"]);
        assert!(h.core.busy(Addr { channel: 1, layer: Some(60) }));
    }

    /// Requirements: RP-226.
    #[test]
    fn one_who_guesses_keeps_nobody_else_out_and_an_admin_hears_of_it() {
        let (mut h, admin, _) = boxed();
        h.line(admin, "SUBSCRIBE STATE", 0);
        let bad = h.connect_by(false, false, false, "10.42.0.9");
        let told: Vec<_> = (0..5).flat_map(|_| h.line(bad, "PAIR wrong x", 0).lines).filter(|(i, _)| *i == admin).map(|(_, l)| l).collect();
        assert!(told.len() == 2 && told[1].contains("it cannot try again for 5 min"), "{told:?}");
        // from there also on another connection
        let again = h.connect_by(false, false, false, "10.42.0.9");
        assert_eq!(lines(&h.line(again, "PAIR wrong x", 0)), ["503 PAIR FAILED"]);
        joins(&mut h, "Tablet", Role::Dj);
    }

    fn hashed(s: &str) -> pair::Hashed {
        pair::Hashed { rounds: 1, salt: "00".into(), hash: s.into() }
    }

    /// A user that an Admin makes; the password's hash is `of-` and the name.
    fn user(h: &mut Hub, admin: Id, name: &str, role: &str) {
        let out = h.line(admin, &format!("USER ADD {name} {role} puck-4-night"), 0);
        assert!(!format!("{:?}", out.jobs).contains("puck"), "never in a log");
        assert_eq!(worked(h, out, Done::Hashed(hashed(&format!("of-{name}"))))[0], "202 USER OK");
    }

    /// Somebody logs in with the right password.
    fn logs_in(h: &mut Hub, id: Id, device: &str, user: &str) -> Value {
        let out = h.line(id, &format!("PAIR PASSWORD puck-4-night {device} USER {user}"), 0);
        let said = worked(h, out, Done::Ok);
        assert_eq!(said[0], "201 PAIR OK", "{said:?}");
        serde_json::from_str(&said[1]).unwrap()
    }

    fn desk(h: &mut Hub) -> Id {
        h.connect_by(false, true, true, "")
    }

    fn users(h: &mut Hub, id: Id) -> Vec<Value> {
        lines(&h.line(id, "USER LIST", 0)).iter().filter_map(|l| serde_json::from_str(l).ok()).collect()
    }

    const LAST: &str = "403 USER ERROR this is the only Admin: make another device an Admin first";

    /// Requirements: RP-240, RP-247.
    #[test]
    fn a_user_logs_in_with_their_own_password_and_has_their_own_role() {
        let (mut h, admin, _) = boxed();
        let new = desk(&mut h);
        assert_eq!(json_of(&h.line(new, "HELLO 0.1 New", 0))["users"], false);
        user(&mut h, admin, "Anna", "DJ");
        user(&mut h, admin, "Bo", "VOLUNTEER");
        // a name is taken in small letters too, and a password is asked as much of as the engine's
        for (l, why) in [
            ("USER ADD anna DJ puck-4-night", "403 USER ERROR another user has that name"),
            ("USER ADD admin DJ puck-4-night", "403 USER ERROR another user has that name"),
            ("USER ADD Cia DJ short", "403 USER ERROR a password has 8 to 128 characters"),
            ("USER REMOVE Cia", "404 USER ERROR no user is called Cia"),
        ] {
            assert_eq!(lines(&h.line(admin, l, 0)), [why], "{l}");
        }
        assert_eq!(json_of(&h.line(new, "HELLO 0.1 New", 0))["users"], true);
        let v = logs_in(&mut h, new, "Booth", "anna");
        assert!(v["role"] == "dj" && v["user"] == "Anna" && v["left"].is_null(), "{v}");
        assert!(lines(&h.line(new, "LOADBG 1-60 goals/a", 0))[0].starts_with("404"), "the song, and not the role");
        assert_eq!(lines(&h.line(new, "USER LIST", 0)), ["403 USER ERROR only an Admin may do that"]);
        // one who helps in a game stays as well: it is the user who is known
        let bo = desk(&mut h);
        let v = logs_in(&mut h, bo, "Stand", "Bo");
        assert!(v["role"] == "volunteer" && v["left"].is_null(), "{v}");
        assert_eq!(lines(&h.line(admin, "KEEP Stand OFF", 0)), ["403 KEEP ERROR a device where a user is logged in always stays"]);
        // it comes back by its token, as the same user
        let back = desk(&mut h);
        let v = json_of(&h.line(back, &format!("HELLO 0.1 Stand TOKEN {}", v["token"].as_str().unwrap()), 0));
        assert!(v["user"] == "Bo" && v["role"] == "volunteer", "{v}");
        let list = users(&mut h, admin);
        assert_eq!((&list[0]["name"], &list[0]["devices"], &list[0]["connected"]), (&json!("Anna"), &json!(["Booth"]), &json!(true)));
        // a browser has no such way in, and in plain text no password is chosen
        let web = h.connect_by(false, true, false, "");
        assert!(lines(&h.line(web, "PAIR PASSWORD puck-4-night Web USER Anna", 0))[0].starts_with("501"));
    }

    /// Requirements: RP-240, RP-247.
    #[test]
    fn a_user_takes_no_other_devices_place_and_another_may_log_in_where_one_is() {
        let (mut h, admin, _) = boxed();
        user(&mut h, admin, "Anna", "DJ");
        user(&mut h, admin, "Bo", "ADMIN");
        let new = desk(&mut h);
        assert_eq!(logs_in(&mut h, new, "Laptop", "Anna")["name"], "Laptop 2", "the Admin's keeps its own");
        assert!(h.let_in(admin));
        // somebody else at the same computer, and theirs is the role from now on
        let v = logs_in(&mut h, new, "\"Laptop 2\"", "Bo");
        assert!(v["name"] == "Laptop 2" && v["user"] == "Bo" && v["role"] == "admin", "{v}");
        assert_eq!(users(&mut h, admin)[0]["devices"], json!([]));
        h.line(new, "UNPAIR Laptop", 0);
        // the only Admin does not become less by it
        let out = h.line(new, "PAIR PASSWORD puck-4-night \"Laptop 2\" USER Anna", 0);
        assert!(worked(&mut h, out, Done::Ok)[0].starts_with("403 PAIR ERROR this is the only Admin"));
        assert!(h.let_in(new));
    }

    /// Requirements: RP-240, RP-247.
    #[test]
    fn a_wrong_password_and_a_user_that_there_is_not_are_the_same() {
        let (mut h, admin, _) = boxed();
        user(&mut h, admin, "Anna", "DJ");
        let bad = h.connect_by(false, true, true, "10.42.0.9");
        for name in ["Anna", "Nobody"] {
            let out = h.line(bad, &format!("PAIR PASSWORD wrong-one Bad USER {name}"), 0);
            assert_eq!(worked(&mut h, out, Done::Refused(403)), ["403 PAIR ERROR wrong password"]);
        }
        // not even if what it was compared with were it
        let out = h.line(bad, "PAIR PASSWORD wrong-one Bad USER Nobody", 0);
        assert!(worked(&mut h, out, Done::Ok)[0].starts_with("403 PAIR ERROR"));
        // without a user it is the engine's, which has none
        let out = h.line(bad, "PAIR PASSWORD puck-4-night Bad", 0);
        assert!(worked(&mut h, out, Done::Ok)[0].starts_with("403 PAIR ERROR"));
        h.line(bad, "PAIR PASSWORD wrong-one Bad USER Anna", 0);
        assert!(lines(&h.line(bad, "PAIR PASSWORD wrong-one Bad USER Anna", 0))[0].starts_with("503 PAIR FAILED"), "after five");
    }

    /// Requirements: RP-240.
    #[test]
    fn a_new_password_logs_out_all_its_computers_but_the_one_that_changes_it() {
        let (mut h, admin, _) = boxed();
        user(&mut h, admin, "Anna", "DJ");
        let (one, two) = (desk(&mut h), desk(&mut h));
        logs_in(&mut h, one, "One", "Anna");
        let token = logs_in(&mut h, two, "Two", "Anna")["token"].as_str().unwrap().to_string();
        // their own, with the old one; nobody else's
        let say = |h: &mut Hub, l: &str| lines(&h.line(one, l, 0)).join(" ");
        assert_eq!(say(&mut h, "USER PASSWORD Anna puck-5-night"), "403 USER ERROR say the old password too");
        for name in ["Bo", "Nobody"] {
            assert_eq!(say(&mut h, &format!("USER PASSWORD {name} puck-5-night")), "403 USER ERROR only an Admin may do that");
        }
        let out = h.line(one, "USER PASSWORD Anna puck-5-night wrong-one", 0);
        assert_eq!(worked(&mut h, out, Done::Refused(403)), ["403 USER ERROR wrong password"]);
        let out = h.line(one, "USER PASSWORD Anna puck-5-night puck-4-night", 0);
        assert!(!format!("{:?}", out.jobs).contains("puck"), "never in a log");
        assert_eq!(worked(&mut h, out, Done::Hashed(hashed("b")))[0], "202 USER OK");
        assert!(h.let_in(one) && !h.let_in(two) && h.let_in(admin));
        let again = desk(&mut h);
        assert!(lines(&h.line(again, &format!("HELLO 0.1 Two TOKEN {token}"), 0))[0].starts_with("503"), "its token is good no more");
        // one that was being tried against the old one is not let in
        let out = h.line(again, "PAIR PASSWORD puck-4-night Three USER Anna", 0);
        let new = h.line(admin, "USER PASSWORD Anna puck-6-night", 0);
        assert_eq!(worked(&mut h, new, Done::Hashed(hashed("c")))[0], "202 USER OK");
        assert!(worked(&mut h, out, Done::Ok)[0].starts_with("403"));
        assert!(!h.let_in(one), "an Admin changed it");

        // the engine's the same, and it leaves the users in
        let set = |h: &mut Hub, by: Id, is: &str| {
            let out = h.line(by, "PASSWORD puck-7-night", 0);
            assert_eq!(worked(h, out, Done::Hashed(hashed(is)))[0], "202 PASSWORD OK");
        };
        set(&mut h, admin, "d");
        let (first, other, anna) = (desk(&mut h), desk(&mut h), desk(&mut h));
        logs_in(&mut h, anna, "Anna", "Anna");
        for (id, name) in [(first, "First"), (other, "Other")] {
            let out = h.line(id, &format!("PAIR PASSWORD puck-7-night {name}"), 0);
            assert_eq!(worked(&mut h, out, Done::Ok)[0], "201 PAIR OK");
        }
        let (named, asked) = (desk(&mut h), "PAIR PASSWORD puck-7-night Named USER admin");
        let out = h.line(named, asked, 0);
        assert!(worked(&mut h, out, Done::Ok)[1].contains(r#""role":"admin""#), "its name may be said");
        set(&mut h, first, "e");
        assert!(h.let_in(first) && !h.let_in(other) && h.let_in(anna) && h.let_in(admin), "the Admin came by a PIN");
        h.line(admin, "PASSWORD NONE", 0);
        assert!(!h.let_in(first) && h.let_in(admin));
    }

    /// Requirements: RP-240, RP-247.
    #[test]
    fn what_an_admin_does_with_a_user_counts_at_once() {
        let (mut h, admin, _) = boxed();
        h.line(admin, "SUBSCRIBE STATE", 0);
        user(&mut h, admin, "Anna", "VOLUNTEER");
        let one = desk(&mut h);
        logs_in(&mut h, one, "One", "Anna");
        assert!(lines(&h.line(admin, "ROLE One DJ", 0))[0].starts_with("403 ROLE ERROR a user is logged in there"));
        let out = h.line(admin, "USER ROLE Anna ADMIN", 0);
        assert!(lines(&out).contains(&"202 USER OK") && lines(&out).contains(&"101 ROLE") && lines(&out).contains(&"101 USER"));
        assert!(!lines(&out).iter().any(|l| l.contains("Anna")), "who the users are is for an Admin to ask");
        assert!(lines(&h.line(one, "USER LIST", 0))[0].starts_with("200"));
        // what was asked by one who is no Admin any more is not done
        let asked = h.line(one, "USER ADD Cia ADMIN puck-4-night", 0);
        h.line(admin, "USER ROLE Anna DJ", 0);
        assert_eq!(worked(&mut h, asked, Done::Hashed(hashed("c")))[0], "403 USER ERROR");
        let out = h.line(admin, "USER LOGOUT Anna", 0);
        assert!(out.close.iter().any(|(i, _)| *i == one) && !h.let_in(one));
        assert!(lines(&out).iter().any(|l| l.contains(r#""why":"user""#)));
        // the user is there still, until they are removed
        let two = desk(&mut h);
        logs_in(&mut h, two, "Two", "Anna");
        h.line(admin, "USER REMOVE Anna", 0);
        assert!(!h.let_in(two) && users(&mut h, admin).is_empty());
        // kept over a restart, without the password itself
        user(&mut h, admin, "Bo", "DJ");
        let (json, mut p) = (h.pairing.to_json(), Pairing::fixed().by_way());
        p.load(&json).unwrap();
        assert!(p.users() == h.pairing.users() && !json.contains("puck"));
    }

    /// An Admin user that is not logged in anywhere is no Admin that is left, as nobody knows that they remember their password. But while there
    /// is one, nobody else becomes an Admin at the box. Requirements: RP-240.
    #[test]
    fn an_admin_who_is_not_logged_in_is_not_the_last_and_keeps_the_box() {
        let (mut h, admin, _) = boxed();
        user(&mut h, admin, "Anna", "ADMIN");
        assert!(lines(&h.line(admin, "UNPAIR Laptop", 0))[0].starts_with("403 UNPAIR ERROR this is the only Admin"));
        let one = desk(&mut h);
        logs_in(&mut h, one, "One", "Anna");
        assert!(lines(&h.line(admin, "UNPAIR Laptop", 0))[0].starts_with("202"));
        for l in ["USER ROLE Anna DJ", "USER LOGOUT Anna", "USER REMOVE Anna"] {
            assert_eq!(lines(&h.line(one, l, 0)), [LAST], "{l}");
        }
        // the engine's own computer may, and then no Admin is in
        let own = h.connect();
        assert!(lines(&h.line(own, "USER LOGOUT Anna", 0))[0].starts_with("202"));
        assert!(!h.pairing.has_admin() && h.pairing.first() == Role::Volunteer);
        h.line(own, "USER REMOVE Anna", 0);
        assert_eq!(h.pairing.first(), Role::Admin, "nobody can come in any more, so whoever stands at the box begins again");
    }

    /// Requirements: RP-239.
    #[test]
    fn a_desktop_pairs_with_the_password_on_its_own_port_and_a_browser_never() {
        let (mut h, laptop, _) = boxed();
        let hello = |h: &mut Hub, desk| {
            let id = h.connect_by(false, true, desk, "");
            (id, json_of(&h.line(id, "HELLO 0.1 New", 0)))
        };
        assert_eq!(hello(&mut h, true).1["password"], false);
        assert_eq!(lines(&h.line(laptop, "PASSWORD", 0)), ["201 PASSWORD OK", r#"{"set":false}"#]);
        for (l, says) in [("PASSWORD short", "403 PASSWORD ERROR a password has 8"), ("PASSWORD", "201")] {
            assert!(lines(&h.line(laptop, l, 0))[0].starts_with(says), "{l}");
        }
        let kept = pair::Hashed { rounds: 1, salt: "00".into(), hash: "11".into() };
        let out = h.line(laptop, "PASSWORD puck-4-night", 0);
        assert!(!format!("{:?}", out.jobs).contains("puck"), "never in a log");
        assert_eq!(worked(&mut h, out, Done::Hashed(kept))[0], "202 PASSWORD OK");
        // in plain text it is not chosen, though this one is an Admin
        let near = joins(&mut h, "Near", Role::Dj);
        h.line(laptop, "ROLE Near ADMIN", 0);
        assert!(lines(&h.line(near, "PASSWORD puck-4-night", 0))[0].starts_with("403 PASSWORD ERROR a password is chosen only over"));

        let (web, v) = hello(&mut h, false);
        assert!(v.get("password").is_none());
        assert!(lines(&h.line(web, "PAIR PASSWORD puck-4-night Web", 0))[0].starts_with("501 PAIR FAILED the password is only for"));
        let (new, v) = hello(&mut h, true);
        assert_eq!(v["password"], true);
        let out = h.line(new, "PAIR PASSWORD wrong New", 0);
        assert_eq!(worked(&mut h, out, Done::Refused(403)), ["403 PAIR ERROR wrong password"]);
        assert!(!h.let_in(new));
        let out = h.line(new, "PAIR PASSWORD puck-4-night New", 0);
        let v: Value = serde_json::from_str(&worked(&mut h, out, Done::Ok)[1]).unwrap();
        assert!(v["left"].is_null() && v["token"].as_str().is_some_and(|t| t.len() == 64) && h.let_in(new), "{v}");
        assert_eq!(v["role"], "admin");
        let dj = joins(&mut h, "Dj", Role::Dj);
        assert_eq!(lines(&h.line(dj, "PASSWORD NONE", 0)), ["403 PASSWORD ERROR only an Admin may do that"]);

        // five wrong ones: closed, and whoever is in is told once
        h.line(laptop, "SUBSCRIBE STATE", 0);
        let (bad, _) = hello(&mut h, true);
        let mut jobs: Vec<Job> = (0..5).flat_map(|_| h.line(bad, "PAIR PASSWORD wrong Bad", 0).jobs).collect();
        assert_eq!(jobs.len(), 5);
        assert_eq!(lines(&h.line(bad, "PAIR PASSWORD wrong Bad", 0)), ["503 PAIR FAILED"]);
        let warned: usize = jobs
            .drain(..)
            .map(|j| h.spotify_done(j, Done::Refused(403), 0).lines.iter().filter(|(i, l)| *i == laptop && l == "101 WARNING").count())
            .sum();
        assert_eq!(warned, 1);
        assert!(h.pin(0).0.is_some(), "a PIN still lets one in");
        assert_eq!(lines(&h.line(new, "PASSWORD NONE", 0))[0], "202 PASSWORD OK");
        assert_eq!(lines(&h.line(bad, "PAIR PASSWORD puck-4-night Bad", 1 << 40)), ["503 PAIR FAILED"]);
    }

    /// Requirements: RP-238, RP-239.
    #[test]
    fn on_an_ordinary_computer_there_is_no_password_and_nobody_is_let_in_for_a_time() {
        let mut h = Hub::new(crate::script::standard(), crate::automation::Automation::boxed());
        let id = h.connect();
        for l in ["KEEP x ON", "PASSWORD", "PASSWORD NONE", "PASSWORD puck-4-night"] {
            assert!(lines(&h.line(id, l, 0))[0].starts_with("501 "), "{l}");
        }
        let out = h.pin(0).0.unwrap();
        let v = json_of(&h.line(id, &format!("PAIR {out} Tablet"), 0));
        assert!(v.get("left").is_none(), "{v}");
    }
}
