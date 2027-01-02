//! Pairing (#5): which screens may control the server from another computer. No I/O of its own: the hub keeps
//! a [`Pairing`], hands its JSON to the store when it changes, and gives it the time and random bytes.
//!
//! - A screen on the server's own machine (a loopback connection) is trusted and needs none of this.
//! - The server has a 6-digit PIN that changes every [`PIN_MS`], shown in its log (not on a kit) and to a trusted or paired
//!   screen (`PAIR`). A PIN pairs one screen and is replaced at once; after [`TRIES`] wrong PINs pairing is closed to the address they
//!   came from, and after [`TRIES_OF_ALL`] to everybody, for longer each time, so guessing takes years ([`Gate`]). They are counted over
//!   PINs that come and go: else four for each would never close it (#668).
//! - A screen that gives the PIN (`PAIR pin "name" [READONLY]`) is given a long random token, kept by the
//!   screen and sent with `HELLO … TOKEN token` from then on. Kept are its SHA-256 (#667: whoever reads the file cannot
//!   log in with it), the name, its role, and when it was paired and last seen.
//! - The PIN or the link says what the screen becomes, not the screen (#846): what the Admin chose who made it, and for the box's own, which
//!   nobody chose for, [`Pairing::first`]. Nobody is given another's name, and there is an Admin left whatever is asked ([`Pairing::last_admin`]).
//! - A link (#764, `PAIR LINK`) pairs one screen without a PIN: its code is given in the PIN's place. It is too long to guess, so a wrong one
//!   is not counted, and it works also while wrong PINs have closed pairing. It is gone after [`PIN_MS`], when it is used, when its maker
//!   makes another or is forgotten, when it came in plain text over somebody
//!   else's network, and at a restart. It never takes another screen's name.
//! - On a box, where some ways in are encrypted and others not (#664), a token is good only for the kind of way it was given on
//!   ([`Pairing::by_way`]): one that went in plain text on the box's own Wi-Fi opens nothing on somebody else's network. A screen that is used
//!   on both has a token for each, under one name; it is listed once, and forgotten as one.
//! - On a box a screen that came by a PIN or a link is let in for [`LEASE_S`] (#770), counted while the engine runs, and by the clock when that
//!   is known to be right ([`Pairing::lend`]). It is never put out while it is connected, nor before it has been away for [`AWAY_MS`]. An
//!   Admin may keep it ([`Pairing::keep`]); an Admin and a DJ are kept from the start.
//! - On a box OV DJ Desktop may pair with the engine's password instead (#763), and is kept. Wrong ones are counted for themselves and close
//!   only that way in. Here is only what it is kept as; the slow work is for `password.rs`.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::line::CODE;
pub use crate::line::Role;
pub use crate::words::Hashed;

/// How long a PIN lasts, and a link's code.
pub const PIN_MS: u64 = 5 * 60_000;
/// Wrong PINs before pairing closes to the address that they come from.
pub const TRIES: u32 = 5;
/// And from any, before it closes to everybody: whoever guesses can take another address.
pub const TRIES_OF_ALL: u32 = 20;
/// The addresses with wrong tries that are remembered: those of the longest ago give way.
const ADDRESSES: usize = 256;
/// The longest that pairing is closed: whoever is to be let in waits no longer than this for somebody who guesses.
const LONGEST_MS: u64 = 60 * 60_000;
/// The wrong PINs are forgotten when a screen has paired, and after this long without one.
const FORGET_MS: u64 = 24 * 60 * 60_000;
/// How long a screen that came by a PIN or a link is let in on a box, in seconds (#770).
pub const LEASE_S: u64 = 6 * 3600;
/// When that is over it is forgotten after so long away: a phone whose screen goes dark is away too.
pub const AWAY_MS: u64 = 15 * 60_000;
/// What is left is saved this often: a plug that is pulled gives nobody more than this.
const SAVE_MS: u64 = 5 * 60_000;

/// How a screen was let in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Way {
    Pin,
    /// A link's code (#764).
    Code,
    /// The engine's password (#763).
    Password,
}

/// Wrong tries at a secret: they close the way in, for longer each time.
#[derive(Default)]
struct Wrong {
    n: u32,
    last: u64,
    /// When the one before that was.
    before: u64,
}

impl Wrong {
    /// One more; for how long it closes the way in, if it does: every `tries` times.
    fn add(&mut self, tries: u32, now: u64) -> Option<u64> {
        if now >= self.last + FORGET_MS {
            self.n = 0;
        }
        self.n = self.n.saturating_add(1);
        (self.before, self.last) = (self.last, now);
        // 5 minutes, then twice as long each time, at most an hour
        let times = (self.n / tries).saturating_sub(1).min(10);
        self.n.is_multiple_of(tries).then_some((PIN_MS << times).min(LONGEST_MS))
    }

    /// One less; whether the way in was closed by it.
    fn take_back(&mut self, tries: u32) -> bool {
        let closed = self.n > 0 && self.n.is_multiple_of(tries);
        self.n = self.n.saturating_sub(1);
        // or whoever logs in each day would never have their mistakes forgotten
        self.last = self.before;
        closed
    }
}

/// Who a wrong try has closed the way in to, and for how long, ms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shut {
    /// To the address it came from: nobody else is kept out by it (#846).
    One(u64),
    All(u64),
}

/// A way in by a secret that can be guessed.
#[derive(Default)]
struct Gate {
    all: Wrong,
    until: u64,
    /// By address: its wrong ones, and until when it is closed to it.
    each: HashMap<String, (Wrong, u64)>,
}

impl Gate {
    fn wrong(&mut self, from: &str, now: u64) -> Option<Shut> {
        if self.each.len() >= ADDRESSES && !self.each.contains_key(from) {
            // never one that is closed, unless all are
            let old = self.each.iter().min_by_key(|(_, (w, until))| (*until > now, w.last)).map(|(a, _)| a.clone());
            self.each.remove(&old.expect("an address"));
        }
        let (wrong, until) = self.each.entry(from.into()).or_default();
        let one = wrong.add(TRIES, now).map(|ms| {
            *until = now + ms;
            Shut::One(ms)
        });
        // no more of one address than close it to itself, or it would keep the others out
        let counts = wrong.n <= TRIES;
        let all = counts.then(|| self.all.add(TRIES_OF_ALL, now)).flatten().map(|ms| {
            self.until = now + ms;
            Shut::All(ms)
        });
        all.or(one)
    }

    /// For how long it is closed to this address, ms; 0: it is open.
    fn shut(&self, from: &str, now: u64) -> u64 {
        self.until.max(self.each.get(from).map_or(0, |(_, until)| *until)).saturating_sub(now)
    }

    /// Somebody knew it.
    fn right(&mut self) {
        *self = Gate::default();
    }

    /// This address knew one of the secrets that are guarded here: its own try, counted as wrong before it was looked at, is taken back, and
    /// what that one closed is open again. The wrong ones stay, or whoever knows one secret could guess at another without end.
    fn not_wrong(&mut self, from: &str) {
        let Some((wrong, until)) = self.each.get_mut(from) else { return };
        if wrong.n <= TRIES && self.all.take_back(TRIES_OF_ALL) {
            self.until = 0;
        }
        if wrong.take_back(TRIES) {
            *until = 0;
        }
    }
}

/// What [`Pairing::lend`] found.
#[derive(Debug, Default, PartialEq)]
pub struct Lent {
    /// The names of those whose time is over: they are forgotten.
    pub over: Vec<String>,
    /// It is time to save the screens.
    pub save: bool,
}

/// A paired screen.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub name: String,
    /// Of its token, as [`kept`] makes it. Files from before #667 have the token itself.
    key: String,
    pub role: Role,
    /// Unix seconds.
    pub paired: u64,
    pub last_seen: u64,
    /// Its token was given over an encrypted connection. None: by an engine that made no difference.
    pub secure: Option<bool>,
    /// The screen whose link let it in (#764). None: a PIN, or the box's own display.
    pub by: Option<String>,
    /// None: by an engine that did not say.
    pub way: Option<Way>,
    /// What is left of the time it is let in for, in seconds. None: it is kept.
    pub left: Option<u64>,
    /// When that is over, Unix seconds, once a clock that is right has said what time it is.
    until: Option<u64>,
    /// Who is logged in there (#925): its role is theirs.
    pub user: Option<String>,
}

/// Somebody with a name and a password of their own (#925).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct User {
    pub name: String,
    pub role: Role,
    password: Hashed,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_seen: Option<u64>,
}

/// A screen that was logged out, and by which kind of way it came.
pub type Out = (String, Option<bool>);

/// The same as it is on disk.
#[derive(Debug, Serialize, Deserialize)]
struct Saved {
    name: String,
    #[serde(rename = "token")]
    key: String,
    /// None: by an engine from before the roles (#846).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    role: Option<Role>,
    /// What such an engine reads instead: an update that fails is undone by itself. To it a Volunteer may only look, as it has nothing between
    /// that and everything.
    #[serde(default)]
    readonly: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    admin: bool,
    #[serde(default)]
    paired: u64,
    #[serde(default)]
    last_seen: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    secure: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    way: Option<Way>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    left: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    until: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    user: Option<String>,
}

impl From<&Screen> for Saved {
    fn from(s: &Screen) -> Saved {
        let s = s.clone();
        Saved {
            name: s.name,
            key: s.key,
            role: Some(s.role),
            readonly: s.role < Role::Dj,
            admin: s.role == Role::Admin,
            paired: s.paired,
            last_seen: s.last_seen,
            secure: s.secure,
            by: s.by,
            way: s.way,
            left: s.left,
            until: s.until,
            user: s.user,
        }
    }
}

impl From<Saved> for Screen {
    fn from(s: Saved) -> Screen {
        let before = match s.way {
            _ if s.readonly => Role::Viewer,
            _ if s.admin => Role::Admin,
            Some(Way::Password) => Role::Admin,
            _ => Role::Dj,
        };
        let role = s.role.unwrap_or(before);
        // one that could do everything stays
        let (left, until) = if role < Role::Dj { (s.left, s.until) } else { (None, None) };
        Screen {
            name: s.name,
            key: s.key,
            role,
            paired: s.paired,
            last_seen: s.last_seen,
            secure: s.secure,
            by: s.by,
            way: s.way,
            left,
            until,
            user: s.user,
        }
    }
}

/// A link that nobody has used yet, or the PIN that an Admin made for a role.
struct Link {
    code: String,
    until: u64,
    /// The screen that made it; None: one on the server's own machine.
    by: Option<String>,
    /// None: as [`Pairing::first`] says when it is used.
    role: Option<Role>,
}

/// A screen that has paired.
#[derive(Debug, PartialEq)]
pub struct Paired {
    pub name: String,
    pub token: String,
    pub role: Role,
    /// Whose link it was.
    pub by: Option<String>,
}

/// The letters and digits of a code: 32 that are not taken for one another.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    version: u32,
    screens: Vec<Saved>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    password: Option<Hashed>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    users: Vec<User>,
}

/// Random bytes: the operating system's in the server, a fixed sequence in tests.
pub type Random = Box<dyn FnMut(&mut [u8]) + Send>;

/// Why `PAIR pin name` was refused: the reply's code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairError {
    /// 403: a wrong PIN, or a name that is not 1–60 characters.
    Wrong,
    /// The same, and it has closed the way in.
    Shuts(Shut),
    /// 503: pairing is closed after too many wrong PINs, for a while.
    Closed,
}

impl PairError {
    pub fn code(self) -> u16 {
        match self {
            PairError::Wrong | PairError::Shuts(_) => 403,
            PairError::Closed => 503,
        }
    }
}

/// Why a user was not logged in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogIn {
    Wrong,
    /// This computer is the only Admin, and would be less.
    LastAdmin,
}

pub struct Pairing {
    screens: Vec<Screen>,
    /// The PIN and until when (hub ms); None while closed.
    pin: Option<String>,
    until: u64,
    /// The PIN that an Admin made for a role.
    made: Option<Link>,
    /// Wrong PINs since a screen paired.
    wrong: Gate,
    password: Option<Hashed>,
    users: Vec<User>,
    /// Tries at them, the users' too.
    tries: Gate,
    /// Until when (hub ms) the time that is left has been counted, and when that was saved.
    counted: u64,
    saved: u64,
    /// When a screen was last connected, by its name and kind of way: only those that have been here since the start.
    here: HashMap<(String, bool), u64>,
    links: Vec<Link>,
    random: Random,
    by_way: bool,
    /// [`LEASE_S`] and [`AWAY_MS`], but for a test that cannot wait.
    lease: u64,
    away: u64,
}

impl Pairing {
    pub fn new(random: Random) -> Pairing {
        Pairing {
            screens: Vec::new(),
            pin: None,
            until: 0,
            made: None,
            wrong: Gate::default(),
            password: None,
            users: Vec::new(),
            tries: Gate::default(),
            counted: 0,
            saved: 0,
            here: HashMap::new(),
            links: Vec::new(),
            random,
            by_way: false,
            lease: LEASE_S,
            away: AWAY_MS,
        }
    }

    /// A token is good only for the kind of way it was given on, encrypted or not. Screens from before that are forgotten: what was sent in
    /// plain text on somebody else's network may have been heard. It is a box then, and lets screens in for a time.
    pub fn by_way(mut self) -> Pairing {
        self.by_way = true;
        self
    }

    /// Let screens in for so long, in seconds, and forget them after so long away.
    pub fn lent_for(mut self, lease: u64, away: u64) -> Pairing {
        (self.lease, self.away) = (lease, away * 1000);
        self
    }

    /// How long a screen is let in for, in seconds.
    pub fn lease(&self) -> u64 {
        self.lease
    }

    pub fn is_by_way(&self) -> bool {
        self.by_way
    }

    /// Random bytes that repeat from run to run: for tests and session files, never for a server.
    pub fn fixed() -> Pairing {
        let mut n: u64 = 0x9e37_79b9_7f4a_7c15;
        Pairing::new(Box::new(move |buf: &mut [u8]| {
            for b in buf {
                // xorshift64*
                n ^= n >> 12;
                n ^= n << 25;
                n ^= n >> 27;
                *b = (n.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 56) as u8;
            }
        }))
    }

    /// The paired screens from their JSON; a file that cannot be read is an error, so it is not overwritten
    /// unnoticed. True when it had what is not to be kept (tokens themselves, from before #667), and is to be saved again.
    pub fn load(&mut self, json: &str) -> Result<bool, String> {
        let f: File = serde_json::from_str(json).map_err(|e| format!("the paired devices cannot be read ({e})"))?;
        // From before the roles: if they give no Admin, it is the one that was kept and could do everything, and paired first.
        let old_kind = f.screens.iter().any(|s| s.role.is_none());
        let first = f.screens.iter().filter(|s| !s.readonly && s.left.is_none() && (!self.by_way || s.secure.is_some())).min_by_key(|s| s.paired);
        let first = first.filter(|_| old_kind).map(|s| s.name.clone());
        self.screens = f.screens.into_iter().map(Screen::from).collect();
        self.password = f.password;
        self.users = f.users;
        let mut old = old_kind;
        for s in self.screens.iter_mut().filter(|s| !s.key.starts_with(HASHED)) {
            s.key = kept(&s.key);
            old = true;
        }
        if self.by_way {
            let n = self.screens.len();
            self.screens.retain(|s| s.secure.is_some());
            if self.screens.len() != n {
                eprintln!("{} devices from before the encryption are forgotten: they pair once more", n - self.screens.len());
                old = true;
            }
        }
        if !self.has_admin() {
            for s in self.screens.iter_mut().filter(|s| first.as_ref() == Some(&s.name) && s.role == Role::Dj) {
                s.role = Role::Admin;
            }
        }
        Ok(old)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&File {
            version: 1,
            screens: self.screens.iter().map(Saved::from).collect(),
            password: self.password.clone(),
            users: self.users.clone(),
        })
        .expect("the screens as JSON")
    }

    pub fn screens(&self) -> &[Screen] {
        &self.screens
    }

    /// Whether there is an Admin among the paired screens.
    pub fn has_admin(&self) -> bool {
        self.screens.iter().any(|s| s.role == Role::Admin)
    }

    /// What a screen becomes by the box's own PIN and link, which nobody chose a role for: whoever stands there is the first Admin, or else
    /// helps in a game.
    pub fn first(&self) -> Role {
        if self.has_admin() || self.admin_can_log_in() { Role::Volunteer } else { Role::Admin }
    }

    /// Whether an Admin can come in with a password, though none is in now: nobody else becomes one at the box meanwhile.
    fn admin_can_log_in(&self) -> bool {
        self.password.is_some() || self.users.iter().any(|u| u.role == Role::Admin)
    }

    /// Whether this screen is the only Admin: nobody could then let anybody in.
    pub fn last_admin(&self, name: &str) -> bool {
        let mut admins = self.screens.iter().filter(|s| s.role == Role::Admin).peekable();
        admins.peek().is_some() && admins.all(|s| s.name == name)
    }

    fn draw_pin(&mut self) -> String {
        let mut b = [0u8; 4];
        // Without bias: draw again above the last whole million.
        let n = loop {
            (self.random)(&mut b);
            let n = u32::from_le_bytes(b);
            if n < 4_294_000_000 {
                break n % 1_000_000;
            }
        };
        format!("{n:06}")
    }

    fn new_pin(&mut self, now: u64) {
        self.pin = Some(self.draw_pin());
        self.until = now + PIN_MS;
    }

    /// The PIN for a role that an Admin asks for, beside the box's own: that one is on a display that others see. As [`Pairing::pin`].
    pub fn pin_as(&mut self, role: Role, by: Option<&str>, now: u64) -> (Option<String>, u64) {
        if let (None, left) = self.pin(now) {
            return (None, left);
        }
        let same = |l: &Link| now < l.until && l.role == Some(role) && l.by.as_deref() == by;
        if !self.made.as_ref().is_some_and(same) {
            let code = loop {
                let n = self.draw_pin();
                if Some(&n) != self.pin.as_ref() {
                    break n;
                }
            };
            self.made = Some(Link { code, until: now + PIN_MS, by: by.map(Into::into), role: Some(role) });
        }
        let made = self.made.as_ref().expect("made just now");
        (Some(made.code.clone()), made.until - now)
    }

    /// The PIN now and the ms it has left, a new one when it is due; None while pairing is closed (with the ms
    /// until it opens).
    pub fn pin(&mut self, now: u64) -> (Option<String>, u64) {
        if now >= self.until {
            self.new_pin(now);
        }
        (self.pin.clone(), self.until - now)
    }

    /// Set the PIN (session files).
    pub fn set_pin(&mut self, pin: &str, now: u64) {
        self.pin = Some(pin.to_string());
        self.until = now + PIN_MS;
        self.wrong.right();
    }

    /// Pair a screen from this address, over an encrypted connection or not. A name that another has gets a number. `readonly`: it wants to
    /// look only, whatever the PIN gives.
    #[allow(clippy::too_many_arguments)]
    pub fn pair(&mut self, pin: &str, name: &str, readonly: bool, from: &str, secure: bool, now: u64, wall: u64) -> Result<Paired, PairError> {
        let (current, _) = self.pin(now);
        let Some(current) = current.filter(|_| self.wrong.shut(from, now) == 0) else { return Err(PairError::Closed) };
        let is = |p: &str| same(pin.as_bytes(), p.as_bytes());
        let (made, by) = self.made.as_ref().filter(|l| now < l.until && is(&l.code)).map_or((None, None), |l| (l.role, l.by.clone()));
        let role = match (made, is(&current)) {
            (Some(role), _) => role,
            (None, true) => self.first(),
            (None, false) => {
                let Some(shut) = self.wrong.wrong(from, now) else { return Err(PairError::Wrong) };
                if let Shut::All(ms) = shut {
                    (self.pin, self.made) = (None, None);
                    self.until = now + ms;
                }
                return Err(PairError::Shuts(shut));
            }
        };
        if !name_ok(name) {
            return Err(PairError::Wrong);
        }
        // A PIN pairs one screen.
        if made.is_some() {
            self.made = None;
        } else {
            self.new_pin(now);
        }
        self.wrong.right();
        let name = self.free_name(name);
        let role = if readonly { Role::Viewer } else { role };
        let token = self.add(&name, role, None, Way::Pin, secure, wall);
        Ok(Paired { name, token, role, by })
    }

    /// This name, with a number when another has it.
    fn free_name(&self, name: &str) -> String {
        let taken = |n: &str| self.screens.iter().any(|s| s.name.to_lowercase() == n.to_lowercase());
        let numbered = |i: u32| {
            let end = format!(" {i}");
            name.chars().take(LONGEST_NAME - end.len()).chain(end.chars()).collect::<String>()
        };
        if taken(name) { (2..).map(numbered).find(|n| !taken(n)).expect("a number that is free") } else { name.to_string() }
    }

    /// A screen in the place of the one that had its name: only for the password, which lets it do with that one as it likes.
    fn anew(&mut self, name: &str, role: Role, how: Way, secure: bool, wall: u64) -> String {
        let way = self.by_way.then_some(secure);
        self.screens.retain(|s| s.name != name || s.secure != way);
        self.void(name);
        self.add(name, role, None, how, secure, wall)
    }

    /// What this screen made to let others in is good no more.
    fn void(&mut self, by: &str) {
        self.links.retain(|l| l.by.as_deref() != Some(by));
        self.made.take_if(|l| l.by.as_deref() == Some(by));
    }

    /// A screen more, and its token.
    fn add(&mut self, name: &str, role: Role, by: Option<String>, how: Way, secure: bool, wall: u64) -> String {
        let mut b = [0u8; 32];
        (self.random)(&mut b);
        let token: String = b.iter().map(|x| format!("{x:02x}")).collect();
        let secure = self.by_way.then_some(secure);
        self.screens.push(Screen {
            name: name.into(),
            key: kept(&token),
            role,
            paired: wall,
            last_seen: wall,
            secure,
            by,
            way: Some(how),
            left: (self.by_way && role < Role::Dj).then_some(self.lease),
            until: None,
            user: None,
        });
        token
    }

    /// Whether the engine has a password.
    pub fn has_password(&self) -> bool {
        self.password.is_some()
    }

    /// Another password, or none. Whoever came by the old one is logged out (#925), but for `but`, which changes it.
    pub fn set_password(&mut self, to: Option<Hashed>, but: Option<&Out>) -> Vec<Out> {
        self.password = to;
        self.tries.right();
        self.log_out(|s| s.user.is_none() && s.way == Some(Way::Password), but)
    }

    fn log_out(&mut self, whom: impl Fn(&Screen) -> bool, but: Option<&Out>) -> Vec<Out> {
        let goes = |s: &Screen| whom(s) && !but.is_some_and(|(name, secure)| *name == s.name && *secure == s.secure);
        let out: Vec<Out> = self.screens.iter().filter(|s| goes(s)).map(|s| (s.name.clone(), s.secure)).collect();
        self.screens.retain(|s| !goes(s));
        for (name, _) in &out {
            self.void(name);
        }
        out
    }

    pub fn users(&self) -> &[User] {
        &self.users
    }

    /// Names are the same in small and capital letters: nobody is to be taken for another.
    pub fn user(&self, name: &str) -> Option<&User> {
        self.users.iter().find(|u| u.name.to_lowercase() == name.to_lowercase())
    }

    pub fn is_taken(&self, name: &str) -> bool {
        name.to_lowercase() == FIRST.to_lowercase() || self.user(name).is_some()
    }

    /// 403: a name that is taken, or is none.
    pub fn add_user(&mut self, name: &str, role: Role, password: Hashed) -> Result<(), u16> {
        if !user_name_ok(name) || self.is_taken(name) {
            return Err(403);
        }
        self.users.push(User { name: name.into(), role, password, last_seen: None });
        Ok(())
    }

    /// Another password for a user, who is logged out everywhere but at `but`.
    pub fn set_users_password(&mut self, name: &str, to: Hashed, but: Option<&Out>) -> Option<Vec<Out>> {
        let at = self.users.iter().position(|u| u.name.to_lowercase() == name.to_lowercase())?;
        self.users[at].password = to;
        Some(self.log_out_user(name, but))
    }

    pub fn log_out_user(&mut self, name: &str, but: Option<&Out>) -> Vec<Out> {
        let name = name.to_lowercase();
        self.log_out(|s| s.user.as_ref().is_some_and(|u| u.to_lowercase() == name), but)
    }

    pub fn remove_user(&mut self, name: &str) -> Vec<Out> {
        self.users.retain(|u| u.name.to_lowercase() != name.to_lowercase());
        self.log_out_user(name, None)
    }

    /// What a user may do from now on, on each computer where they are logged in: those are given back.
    pub fn set_users_role(&mut self, name: &str, role: Role) -> Vec<Out> {
        let name = name.to_lowercase();
        for u in self.users.iter_mut().filter(|u| u.name.to_lowercase() == name) {
            u.role = role;
        }
        let mut of = Vec::new();
        for s in self.screens.iter_mut().filter(|s| s.user.as_ref().is_some_and(|u| u.to_lowercase() == name)) {
            s.role = role;
            of.push((s.name.clone(), s.secure));
        }
        if role < Role::Admin {
            for (name, _) in &of {
                self.void(name);
            }
        }
        of
    }

    /// Whether the only Admins that are in are this user: one that is not logged in anywhere is no Admin that is left.
    pub fn last_admin_is_user(&self, name: &str) -> bool {
        let mut admins = self.screens.iter().filter(|s| s.role == Role::Admin).peekable();
        admins.peek().is_some() && admins.all(|s| s.user.as_ref().is_some_and(|u| u.to_lowercase() == name.to_lowercase()))
    }

    /// Who is logged in at this screen.
    pub fn user_at(&self, name: &str, secure: bool) -> Option<&str> {
        self.of(Some(name), secure)?.user.as_deref()
    }

    /// A user says their old password, to have another: what to compare it with. It is counted as [`Pairing::try_password`] does.
    pub fn try_old(&mut self, user: &str, from: &str, now: u64) -> Result<Hashed, PairError> {
        if self.tries.shut(from, now) > 0 {
            return Err(PairError::Closed);
        }
        let is = self.user(user).ok_or(PairError::Wrong)?.password.clone();
        self.tries.wrong(from, now);
        Ok(is)
    }

    pub fn is_password_of(&self, user: &str, is: &Hashed) -> bool {
        self.user(user).is_some_and(|u| u.password == *is)
    }

    /// The old one was right, from this address.
    pub fn knew_old(&mut self, from: &str) {
        self.tries.not_wrong(from);
    }

    /// Somebody tries the password: what to compare it with. It is counted as wrong until [`Pairing::pair_by_password`] says otherwise, as many
    /// may come at once while one is looked at.
    /// A user that there is not is not told from a wrong password, by the time it takes either.
    pub fn try_password(&mut self, user: Option<&str>, name: &str, from: &str, now: u64) -> Result<Hashed, PairError> {
        if self.password.is_none() && self.users.is_empty() || self.tries.shut(from, now) > 0 {
            return Err(PairError::Closed);
        }
        let is = match user {
            None => self.password.clone(),
            Some(u) => self.user(u).map(|u| u.password.clone()),
        };
        let is = is.unwrap_or_else(Hashed::nobodys);
        if !name_ok(name) {
            return Err(PairError::Wrong);
        }
        self.tries.wrong(from, now);
        Ok(is)
    }

    /// How long the password is closed for to this address, ms, and whether that is to everybody.
    pub fn password_shut(&self, from: &str, now: u64) -> (u64, bool) {
        (self.tries.shut(from, now), self.tries.until > now)
    }

    /// A user's password was the one that is `against`: pair the screen as them, and it stays. It takes the place of one of theirs with that
    /// name, or of `its`, the one that this connection is; any other keeps its name, and this gets a number. 403 when the only Admin would be
    /// less. Not when they have another password by now.
    #[allow(clippy::too_many_arguments)]
    pub fn log_in(
        &mut self,
        against: &Hashed,
        user: &str,
        name: &str,
        its: Option<&str>,
        from: &str,
        secure: bool,
        wall: u64,
    ) -> Result<Paired, LogIn> {
        let Some(u) = self.user(user).filter(|u| u.password == *against).cloned() else { return Err(LogIn::Wrong) };
        let way = self.by_way.then_some(secure);
        let theirs = self.of(Some(name), secure).is_some_and(|s| s.user.as_ref() == Some(&u.name));
        let same = theirs || its == Some(name) && self.of(its, secure).is_some();
        if same
            && u.role < Role::Admin
            && !self.screens.iter().any(|s| s.role == Role::Admin && (s.name != name || s.secure != way))
            && self.has_admin()
        {
            return Err(LogIn::LastAdmin);
        }
        // who is an Admin has nothing left to guess
        if u.role == Role::Admin {
            self.tries.right()
        } else {
            self.tries.not_wrong(from)
        }
        let name = if same { name.to_string() } else { self.free_name(name) };
        let token = self.anew(&name, u.role, Way::Password, secure, wall);
        let s = self.screens.last_mut().expect("the one that is new");
        (s.user, s.left) = (Some(u.name.clone()), None);
        self.saw(&u.name, wall);
        Ok(Paired { name, token, role: u.role, by: None })
    }

    fn saw(&mut self, user: &str, wall: u64) {
        if let Some(u) = self.users.iter_mut().find(|u| u.name == user) {
            u.last_seen = Some(wall);
        }
    }

    /// The password was the one that is `against`: pair the screen, which is an Admin. Not when there is another password by now.
    pub fn pair_by_password(&mut self, against: &Hashed, name: &str, secure: bool, wall: u64) -> Result<String, PairError> {
        if self.password.as_ref() != Some(against) {
            return Err(PairError::Wrong);
        }
        self.tries.right();
        Ok(self.anew(name, Role::Admin, Way::Password, secure, wall))
    }

    /// Time goes on: what is left for those who are let in for a time (#770). `here` are the names of those that are connected, and by which
    /// kind of way; `real` is the time, Unix seconds, when the clock is known to be right. A box has none while it is off, so only then what
    /// passed meanwhile counts.
    pub fn lend(&mut self, here: &[(&str, bool)], real: Option<u64>, now: u64) -> Lent {
        let mut out = Lent::default();
        let passed = now.saturating_sub(self.counted) / 1000;
        if !self.by_way || passed == 0 {
            return out;
        }
        self.counted += passed * 1000;
        for (name, secure) in here {
            self.here.insert((name.to_string(), *secure), now);
        }
        for s in &mut self.screens {
            let Some(left) = s.left.as_mut() else { continue };
            *left = left.saturating_sub(passed);
            if let Some(t) = real {
                out.save |= s.until.is_none();
                *left = (*left).min(s.until.get_or_insert(t + *left).saturating_sub(t));
            }
        }
        let (seen, away) = (&self.here, self.away);
        self.screens.retain(|s| {
            let secure = s.secure == Some(true);
            let over = s.left == Some(0)
                && !here.contains(&(s.name.as_str(), secure))
                && match seen.get(&(s.name.clone(), secure)) {
                    Some(last) => now >= last + away,
                    // not here since the start: it was over while the box was off, or it had that long to come
                    None => now >= away || real.zip(s.until).is_some_and(|(t, u)| t >= u + away / 1000),
                };
            if over {
                out.over.push(s.name.clone());
            }
            !over
        });
        let gone = |by: &Option<String>| by.as_ref().is_some_and(|b| out.over.contains(b) && !self.screens.iter().any(|s| s.name == *b));
        self.links.retain(|l| !gone(&l.by));
        self.made.take_if(|l| gone(&l.by));
        let lent = self.screens.iter().any(|s| s.left.is_some());
        out.save |= !out.over.is_empty() || lent && now >= self.saved + SAVE_MS;
        if out.save {
            self.saved = now;
        }
        out
    }

    /// How long ago this screen was last connected, ms; None: not since the start.
    pub fn away(&self, name: &str, now: u64) -> Option<u64> {
        [false, true].iter().filter_map(|w| self.here.get(&(name.to_string(), *w))).max().map(|last| now.saturating_sub(*last))
    }

    /// Keep a screen, or let it in for a time from now: 404 when none has that name, 403 for a DJ or an Admin, who stay anyway.
    pub fn keep(&mut self, name: &str, on: bool) -> Result<(), u16> {
        let its = || self.screens.iter().filter(|s| s.name == name);
        if its().next().is_none() {
            return Err(404);
        }
        if !on && its().any(|s| s.role >= Role::Dj || s.user.is_some()) {
            return Err(403);
        }
        for s in self.screens.iter_mut().filter(|s| s.name == name) {
            (s.left, s.until) = ((!on && self.by_way).then_some(self.lease), None);
        }
        Ok(())
    }

    /// What is left for this screen; None: it is kept.
    pub fn left(&self, name: &str, secure: bool) -> Option<u64> {
        self.of(Some(name), secure)?.left
    }

    fn of(&self, name: Option<&str>, secure: bool) -> Option<&Screen> {
        let way = self.by_way.then_some(secure);
        self.screens.iter().find(|s| Some(s.name.as_str()) == name && s.secure == way)
    }

    /// The code of a new link, instead of the one that this screen made before.
    pub fn link(&mut self, by: Option<&str>, role: Option<Role>, now: u64) -> String {
        self.links.retain(|l| l.by.as_deref() != by && now < l.until);
        let mut b = [0u8; CODE];
        (self.random)(&mut b);
        let code: String = b.iter().map(|x| LETTERS[usize::from(x % 32)] as char).collect();
        self.links.push(Link { code: code.clone(), until: now + PIN_MS, by: by.map(Into::into), role });
        code
    }

    /// Somebody may have heard this link's code: it is good no more. Whether there was such a link.
    pub fn spoil(&mut self, code: &str) -> bool {
        let (code, n) = (code.to_ascii_uppercase(), self.links.len());
        self.links.retain(|l| !same(l.code.as_bytes(), code.as_bytes()));
        self.links.len() < n
    }

    /// Pair a screen with a link's code. A name that another has gets a number.
    pub fn pair_by_link(&mut self, code: &str, name: &str, secure: bool, now: u64, wall: u64) -> Result<Paired, PairError> {
        self.links.retain(|l| now < l.until);
        let code = code.to_ascii_uppercase();
        let at = self.links.iter().position(|l| same(l.code.as_bytes(), code.as_bytes())).ok_or(PairError::Wrong)?;
        if !name_ok(name) {
            return Err(PairError::Wrong);
        }
        let Link { by, role, .. } = self.links.remove(at);
        let role = role.unwrap_or_else(|| self.first());
        let name = self.free_name(name);
        let token = self.add(&name, role, by.clone(), Way::Code, secure, wall);
        Ok(Paired { name, token, role, by })
    }

    /// The screen this token belongs to, when it comes over such a connection.
    pub fn screen(&self, token: &str, secure: bool) -> Option<&Screen> {
        let key = kept(token);
        self.screens.iter().find(|s| same(s.key.as_bytes(), key.as_bytes()) && (!self.by_way || s.secure == Some(secure)))
    }

    /// A screen said HELLO with its token.
    pub fn seen(&mut self, name: &str, secure: bool, wall: u64) {
        let way = self.by_way.then_some(secure);
        if let Some(s) = self.screens.iter_mut().find(|s| s.name == name && s.secure == way) {
            s.last_seen = wall;
            if let Some(u) = s.user.clone() {
                self.saw(&u, wall);
            }
        }
    }

    /// What a screen may do from now on: 404 when none has that name. An Admin and a DJ are kept; one who is less from now on has what time it
    /// had. That an Admin is left is for who asks ([`Pairing::last_admin`]).
    pub fn set_role(&mut self, name: &str, role: Role) -> Result<(), u16> {
        let mut r = Err(404);
        for s in self.screens.iter_mut().filter(|s| s.name == name) {
            s.role = role;
            if role >= Role::Dj {
                (s.left, s.until) = (None, None);
            }
            r = Ok(());
        }
        if role < Role::Admin {
            self.void(name);
        }
        r
    }

    /// The screens, each once: one that has paired on both kinds of way may do what it may on either, and was seen when it was last.
    /// Let in for a time on one of them, it is listed so: keeping it is then for both.
    pub fn listed(&self) -> Vec<Screen> {
        let mut all: Vec<Screen> = Vec::new();
        for s in &self.screens {
            match all.iter_mut().find(|a| a.name == s.name) {
                None => all.push(s.clone()),
                Some(a) => {
                    a.role = a.role.max(s.role);
                    if s.paired >= a.paired {
                        (a.paired, a.by, a.way) = (s.paired, s.by.clone(), s.way);
                    }
                    a.user = a.user.take().or_else(|| s.user.clone());
                    a.left = a.left.into_iter().chain(s.left).min();
                    a.last_seen = a.last_seen.max(s.last_seen);
                }
            }
        }
        all
    }

    /// The tokens that a screen of this name has, as they are kept here.
    pub fn tokens(&self, name: &str) -> Vec<String> {
        self.screens.iter().filter(|s| s.name == name).map(|s| s.key.clone()).collect()
    }

    /// Forget a screen: false when none has that name.
    pub fn unpair(&mut self, name: &str) -> bool {
        let n = self.screens.len();
        self.screens.retain(|s| s.name != name);
        self.void(name);
        self.screens.len() != n
    }
}

const LONGEST_NAME: usize = 60;

/// Whoever logs in with the engine's password may say this name, or none: no user has it.
pub const FIRST: &str = "Admin";

pub fn name_ok(name: &str) -> bool {
    (1..=LONGEST_NAME).contains(&name.chars().count()) && !name.chars().any(char::is_control)
}

/// And a user's: two that look the same in the list are one too many, so nothing at its ends that is not seen.
pub fn user_name_ok(name: &str) -> bool {
    let unseen = |c: char| {
        c.is_whitespace() || matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
    };
    name_ok(name) && !name.starts_with(unseen) && !name.ends_with(unseen)
}

const HASHED: &str = "sha256:";

/// What is kept of a token. It is 256 random bits, so a plain hash cannot be guessed back.
fn kept(token: &str) -> String {
    Sha256::digest(token).iter().fold(HASHED.to_string(), |s, b| s + &format!("{b:02x}"))
}

/// What a Spotify login that this device keeps here is encrypted with (#733). It cannot be made from what is kept of the token.
pub fn login_key(token: &str) -> spotify::Key {
    spotify::Key { secret: Sha256::new().chain_update("ovdj spotify login\n").chain_update(token).finalize().into(), token: kept(token) }
}

/// Equal, in a time that does not depend on where they differ.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    /// Requirements: RP-29.
    #[test]
    fn the_pin_has_six_digits_and_changes_when_due() {
        let mut p = Pairing::fixed();
        let (a, left) = p.pin(0);
        let a = a.unwrap();
        assert_eq!(a.len(), 6);
        assert!(a.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(left, PIN_MS);
        assert_eq!(p.pin(PIN_MS - 1), (Some(a.clone()), 1));
        let (b, left) = p.pin(PIN_MS);
        assert_ne!(b.unwrap(), a);
        assert_eq!(left, PIN_MS);
    }

    /// Requirements: RP-29, RP-30.
    #[test]
    fn a_pin_pairs_one_screen_and_its_token_is_kept() {
        let mut p = Pairing::fixed();
        p.set_pin("123456", 0);
        let t = p.pair("123456", "Tablet", false, "", false, 1_000, 1_766_000_000).unwrap().token;
        assert_eq!(t.len(), 64);
        assert_eq!(p.screen(&t, false).unwrap().name, "Tablet");
        assert!(p.screen("nope", false).is_none());
        assert_ne!(p.pin(2_000).0.as_deref(), Some("123456"), "a new PIN after a pairing");
        assert_eq!(p.pair("123456", "Other", false, "", false, 2_000, 0), Err(PairError::Wrong));

        // Kept and read back.
        let mut q = Pairing::fixed();
        q.load(&p.to_json()).unwrap();
        assert_eq!(q.screens(), p.screens());
        assert!(q.load("{").is_err());

        // Under a name that another has: one more, and the first is as it was.
        let pin = p.pin(3_000).0.unwrap();
        let b = p.pair(&pin, "tablet", true, "", false, 3_000, 0).unwrap();
        assert_eq!((b.name.as_str(), b.role, p.screens().len()), ("tablet 2", Role::Viewer, 2));
        assert!(p.screen(&t, false).is_some_and(|s| s.role == Role::Admin) && p.screen(&b.token, false).is_some());
        p.seen("Tablet", false, 42);
        assert_eq!(p.screens()[0].last_seen, 42);
        assert!(p.unpair("Tablet"));
        assert!(!p.unpair("Tablet"));
        assert!(p.screen(&t, false).is_none());
    }

    /// Requirements: RP-30.
    #[test]
    fn the_file_has_no_token_and_one_from_before_still_lets_its_screen_in() {
        let mut p = Pairing::fixed();
        p.set_pin("123456", 0);
        let t = p.pair("123456", "Tablet", false, "", false, 0, 0).unwrap().token;
        let file = p.to_json();
        assert!(!file.contains(&t));
        // what the file has is no token
        let key = p.screens()[0].key.clone();
        assert!(file.contains(&key));
        assert!(p.screen(&key, false).is_none() && p.screen(key.trim_start_matches(HASHED), false).is_none());

        let old = r#"{"version":1,"screens":[{"name":"Desk","token":"00aa11","admin":true},{"name":"Phone","token":"22bb33","readonly":true}]}"#;
        assert_eq!(p.load(old), Ok(true));
        assert!(p.screen("00aa11", false).is_some_and(|s| s.name == "Desk" && s.role == Role::Admin));
        assert!(p.screen("22bb33", false).is_some_and(|s| s.name == "Phone" && s.role == Role::Viewer));
        let new = p.to_json();
        assert!(!new.contains("00aa11") && !new.contains("22bb33"));
        assert_eq!(p.load(&new), Ok(false), "once");
        assert!(p.screen("00aa11", false).is_some());
    }

    /// Requirements: RP-232.
    #[test]
    fn a_token_is_good_only_for_the_kind_of_way_it_was_given_on() {
        let mut p = Pairing::fixed().by_way();
        let old = r#"{"version":1,"screens":[{"name":"Desk","token":"00aa11","admin":true}]}"#;
        assert_eq!(p.load(old), Ok(true), "to be saved without it");
        assert!(p.screens().is_empty(), "every device pairs once more");
        let mut tokens = Vec::new();
        for (name, secure) in [("Phone", false), ("Desk", true)] {
            let pin = p.pin(0).0.unwrap();
            tokens.push(p.pair(&pin, name, false, "", secure, 0, 0).unwrap().token);
        }
        let json = p.to_json();
        assert_eq!(p.load(&json), Ok(false));
        assert!(p.screen(&tokens[0], false).is_some() && p.screen(&tokens[0], true).is_none());
        assert!(p.screen(&tokens[1], true).is_some() && p.screen(&tokens[1], false).is_none());
    }

    /// Requirements: RP-232.
    #[test]
    fn a_phone_from_before_that_is_used_on_both_networks_is_one_device() {
        let mut p = Pairing::fixed().by_way();
        let of = |secure: bool, readonly: bool, seen: u32| json!({"name": "Phone", "token": format!("0{seen}"), "secure": secure, "readonly": readonly, "paired": seen, "last_seen": seen});
        p.load(&json!({"version": 1, "screens": [of(false, false, 9), of(true, true, 2)]}).to_string()).unwrap();
        let all = p.listed();
        assert_eq!((all.len(), all[0].role, all[0].paired, all[0].last_seen), (1, Role::Admin, 9, 9));
        assert!(p.screen("02", true).is_some_and(|s| s.role == Role::Viewer), "the one gives the other no rights");
        assert!(p.last_admin("Phone"));
        p.set_role("Phone", Role::Dj).unwrap();
        assert!(p.screens().iter().all(|s| s.role == Role::Dj), "what an Admin says is for both");
        assert!(p.unpair("Phone"));
        assert!(p.screens().is_empty());
    }

    /// `n` wrong PINs from there at `now`: what the last did.
    fn guess(p: &mut Pairing, from: &str, n: u32, now: u64) -> PairError {
        (0..n).map(|_| p.pair("wrong", "x", false, from, false, now, 0).unwrap_err()).last().unwrap()
    }

    /// Requirements: RP-29, RP-226.
    #[test]
    fn wrong_pins_close_pairing_to_the_one_who_guesses_and_to_nobody_else() {
        let mut p = Pairing::fixed();
        assert_eq!(guess(&mut p, "10.0.0.9", TRIES - 1, 0), PairError::Wrong);
        assert_eq!(guess(&mut p, "10.0.0.9", 1, PIN_MS), PairError::Shuts(Shut::One(PIN_MS)), "over PINs that come and go");
        let pin = p.pin(PIN_MS).0.expect("it is open still");
        assert_eq!(p.pair(&pin, "x", false, "10.0.0.9", false, PIN_MS, 0), Err(PairError::Closed), "even with the right PIN");
        let role = p.pin_as(Role::Dj, None, PIN_MS).0.unwrap();
        assert_eq!(p.pair(&role, "x", false, "10.0.0.9", false, PIN_MS, 0), Err(PairError::Closed));
        assert!(p.pair(&pin, "x", false, "10.0.0.7", false, PIN_MS, 0).is_ok());
    }

    /// Requirements: RP-226.
    #[test]
    fn one_address_never_closes_it_to_the_others() {
        let mut p = Pairing::fixed();
        for i in 0..3_000u64 {
            let (now, pin) = (i * 10_000, "none");
            assert!(!matches!(p.pair(pin, "x", false, "10.42.0.9", true, now, 0), Err(PairError::Shuts(Shut::All(_)))), "{i}");
        }
        let now = 30_000_000;
        let pin = p.pin(now).0.expect("open");
        assert!(p.pair(&pin, "Phone", false, "10.42.0.10", true, now, 0).is_ok());
    }

    /// Requirements: RP-226.
    #[test]
    fn each_time_wrong_pins_close_pairing_it_is_for_longer() {
        let mut p = Pairing::fixed();
        let mut now = 0;
        for minutes in [5, 10, 20] {
            assert_eq!(guess(&mut p, "a", TRIES, now), PairError::Shuts(Shut::One(minutes * 60_000)));
            now += minutes * 60_000;
        }
        // from ever new addresses: to everybody
        let mut p = Pairing::fixed();
        let mut now = 0;
        for minutes in [5, 10, 20, 40, 60, 60] {
            p.pin_as(Role::Dj, None, now);
            let last = (0..TRIES_OF_ALL).map(|i| guess(&mut p, &format!("{now} {i}"), 1, now)).last();
            assert_eq!(last, Some(PairError::Shuts(Shut::All(minutes * 60_000))));
            assert_eq!((p.pin(now), p.pin_as(Role::Dj, None, now).0), ((None, minutes * 60_000), None));
            now += minutes * 60_000;
            assert!(p.pin(now).0.is_some());
        }
        // a screen that pairs, or a day without a wrong one: from the start again
        let pin = p.pin(now).0.unwrap();
        assert!(p.pair(&pin, "x", false, "", false, now, 0).is_ok());
        for wait in [0, FORGET_MS] {
            now += wait;
            assert_eq!(guess(&mut p, "a", TRIES, now), PairError::Shuts(Shut::One(PIN_MS)));
        }
    }

    /// Requirements: RP-226.
    #[test]
    fn the_addresses_that_are_remembered_are_few_and_a_closed_one_stays() {
        let mut g = Gate::default();
        (0..TRIES).for_each(|_| _ = g.wrong("bad", 0));
        (0..1000).for_each(|i| _ = g.wrong(&i.to_string(), 1 + i));
        assert!(g.each.len() <= ADDRESSES && g.each["bad"].1 == PIN_MS);
    }

    /// Requirements: RP-29.
    #[test]
    fn a_name_is_one_to_sixty_characters() {
        let mut p = Pairing::fixed();
        p.set_pin("123456", 0);
        assert_eq!(p.pair("123456", "", false, "", false, 0, 0), Err(PairError::Wrong));
        assert_eq!(p.pair("123456", &"x".repeat(61), false, "", false, 0, 0), Err(PairError::Wrong));
        assert!(p.pair("123456", "Läktaren", false, "", false, 0, 0).is_ok());
    }

    /// Requirements: RP-233.
    #[test]
    fn a_link_pairs_one_screen_and_says_whose_it_was() {
        let mut p = Pairing::fixed();
        let code = p.link(Some("Laptop"), Some(Role::Dj), 0);
        assert!(crate::line::is_code(&code) && code.bytes().all(|b| LETTERS.contains(&b)), "{code}");
        let a = p.pair_by_link(&code.to_lowercase(), "iPhone", false, 1, 7).unwrap();
        assert_eq!((a.name.as_str(), a.role, a.by.as_deref()), ("iPhone", Role::Dj, Some("Laptop")));
        assert_eq!(p.screen(&a.token, false).unwrap().by.as_deref(), Some("Laptop"));
        assert_eq!(p.pair_by_link(&code, "iPhone", false, 2, 7), Err(PairError::Wrong), "one screen");
        // the name of another is never taken, and the code says what it may do
        let code = p.link(None, Some(Role::Viewer), 3);
        let b = p.pair_by_link(&code, "iphone", false, 4, 7).unwrap();
        assert_eq!((b.name.as_str(), b.role, b.by), ("iphone 2", Role::Viewer, None));
        assert!(p.screen(&a.token, false).is_some());
        let long = "x".repeat(60);
        for want in [long.clone(), "x".repeat(58) + " 2"] {
            let code = p.link(None, Some(Role::Dj), 5);
            assert_eq!(p.pair_by_link(&code, &long, false, 5, 7).unwrap().name, want);
        }
    }

    /// Requirements: RP-233.
    #[test]
    fn a_link_is_gone_when_it_is_old_or_its_maker_makes_another_or_is_forgotten() {
        let mut p = Pairing::fixed();
        let old = p.link(Some("Laptop"), Some(Role::Dj), 0);
        assert_eq!(p.pair_by_link(&old, "x", false, PIN_MS, 0), Err(PairError::Wrong));
        let (first, other) = (p.link(Some("Laptop"), Some(Role::Dj), 0), p.link(Some("Tablet"), Some(Role::Dj), 0));
        let second = p.link(Some("Laptop"), Some(Role::Dj), 1);
        assert_eq!(p.pair_by_link(&first, "x", false, 2, 0), Err(PairError::Wrong));
        assert!(p.pair_by_link(&other, "x", false, 2, 0).is_ok(), "another's stays");
        p.unpair("Laptop");
        assert_eq!(p.pair_by_link(&second, "x", false, 2, 0), Err(PairError::Wrong));
    }

    /// Requirements: RP-233.
    #[test]
    fn a_wrong_code_closes_nothing_and_a_right_one_works_while_pairing_is_closed() {
        let mut p = Pairing::fixed();
        for _ in 0..3 * TRIES {
            assert_eq!(p.pair_by_link("K7QM2XWD9RTB4HNC", "x", false, 0, 0), Err(PairError::Wrong));
        }
        assert!(p.pin(0).0.is_some());
        (0..4).for_each(|a| _ = guess(&mut p, &a.to_string(), TRIES, 0));
        assert!(p.pin(0).0.is_none());
        let code = p.link(None, Some(Role::Dj), 0);
        assert_eq!(p.pair_by_link(&code, "", false, 0, 0), Err(PairError::Wrong));
        assert!(p.pair_by_link(&code, "x", false, 0, 0).is_ok(), "a bad name did not use it up");
        assert!(p.pin(0).0.is_none(), "it opens nothing for those who guess PINs");
    }

    /// A box, and a screen that a PIN lets in: over an encrypted connection.
    fn lent(p: &mut Pairing, name: &str, now: u64) -> String {
        let pin = p.pin_as(Role::Volunteer, None, now).0.unwrap();
        p.pair(&pin, name, false, "", true, now, 0).unwrap().token
    }

    const SIX: u64 = LEASE_S * 1000;

    /// Requirements: RP-238.
    #[test]
    fn a_pin_and_a_link_let_a_screen_in_for_six_hours_on_a_box_only() {
        let mut p = Pairing::fixed().by_way();
        let a = lent(&mut p, "Phone", 0);
        let code = p.link(Some("Phone"), Some(Role::Viewer), 0);
        let b = p.pair_by_link(&code, "Tablet", false, 0, 0).unwrap().token;
        assert_eq!((p.left("Phone", true), p.left("Tablet", false)), (Some(LEASE_S), Some(LEASE_S)));
        assert_eq!(p.screens().iter().map(|s| s.way).collect::<Vec<_>>(), [Some(Way::Pin), Some(Way::Code)]);
        assert!(p.lend(&[], None, SIX - 1000).over.is_empty() && p.screen(&a, true).is_some());
        assert_eq!(p.lend(&[], None, SIX).over, ["Phone", "Tablet"]);
        assert!(p.screen(&a, true).is_none() && p.screen(&b, false).is_none());

        let mut p = Pairing::fixed();
        let pin = p.pin(0).0.unwrap();
        p.pair(&pin, "Phone", false, "", false, 0, 0).unwrap();
        assert!(p.lend(&[], Some(1), 100 * SIX).over.is_empty() && p.screens()[0].left.is_none());
    }

    /// Requirements: RP-238.
    #[test]
    fn a_screen_in_use_is_never_put_out_and_one_that_goes_dark_has_a_quarter() {
        let mut p = Pairing::fixed().by_way();
        lent(&mut p, "Phone", 0);
        let here: &[(&str, bool)] = &[("Phone", true)];
        assert!(p.lend(here, None, 2 * SIX).over.is_empty());
        assert_eq!(p.left("Phone", true), Some(0));
        assert!(p.lend(&[], None, 2 * SIX + AWAY_MS - 1000).over.is_empty());
        // back again: from the start
        assert!(p.lend(here, None, 2 * SIX + AWAY_MS).over.is_empty());
        assert!(p.lend(&[], None, 2 * SIX + 2 * AWAY_MS - 1000).over.is_empty());
        // the same name by the other kind of way is another connection
        assert_eq!(p.lend(&[("Phone", false)], None, 2 * SIX + 2 * AWAY_MS).over, ["Phone"]);
    }

    /// Requirements: RP-238.
    #[test]
    fn while_the_box_is_off_time_counts_only_where_the_clock_is_known() {
        const DAY: u64 = 24 * 3600;
        let again = |json: &str| {
            let mut p = Pairing::fixed().by_way();
            p.load(json).unwrap();
            p
        };
        // no clock at all: two hours are gone, and a week in a bag is nothing
        let mut p = Pairing::fixed().by_way();
        lent(&mut p, "Phone", 0);
        p.lend(&[], None, 2 * 3_600_000);
        let json = p.to_json();
        let mut p = again(&json);
        p.lend(&[], None, 1000);
        assert_eq!(p.left("Phone", true), Some(LEASE_S - 2 * 3600 - 1));
        // now it is right, for the first time: a clock that jumps takes nothing away
        assert!(p.lend(&[], Some(1_800_000_000), 2000).save);
        assert_eq!(p.left("Phone", true), Some(LEASE_S - 2 * 3600 - 2));
        // the next day it is over at once, when the clock is right again and the phone is not there
        let json = p.to_json();
        let mut p = again(&json);
        assert!(p.lend(&[], None, 1000).over.is_empty());
        assert_eq!(p.lend(&[], Some(1_800_000_000 + DAY), 2000).over, ["Phone"]);
        // in use it stays
        let mut p = again(&json);
        assert!(p.lend(&[("Phone", true)], Some(1_800_000_000 + DAY), 1000).over.is_empty());
        assert!(p.lend(&[], Some(1_800_000_000 + DAY + 1), 2000).over.is_empty(), "and has its quarter");
    }

    /// Requirements: RP-238.
    #[test]
    fn what_is_left_is_saved_now_and_then_and_never_for_those_who_are_kept() {
        let mut p = Pairing::fixed().by_way();
        lent(&mut p, "Phone", 0);
        let saves = |p: &mut Pairing| (1..=3600).filter(|s| p.lend(&[], None, s * 1000).save).count();
        assert_eq!(saves(&mut p), 12);
        let mut p = Pairing::fixed().by_way();
        lent(&mut p, "Phone", 0);
        p.keep("Phone", true).unwrap();
        assert_eq!(saves(&mut p), 0);
    }

    /// Requirements: RP-238, RP-240.
    #[test]
    fn an_admin_and_a_dj_are_kept_and_others_when_an_admin_says_so() {
        let mut p = Pairing::fixed().by_way();
        assert_eq!(p.keep("Phone", true), Err(404));
        for (name, role, left) in [("Desk", Role::Dj, None), ("Phone", Role::Volunteer, Some(LEASE_S)), ("Board", Role::Viewer, Some(LEASE_S))] {
            let code = p.link(None, Some(role), 0);
            p.pair_by_link(&code, name, true, 0, 0).unwrap();
            assert_eq!(p.left(name, true), left, "{name}");
        }
        p.keep("Phone", true).unwrap();
        assert_eq!(p.left("Phone", true), None);
        p.keep("Phone", false).unwrap();
        assert_eq!(p.left("Phone", true), Some(LEASE_S));
        p.set_role("Phone", Role::Admin).unwrap();
        assert_eq!((p.left("Phone", true), p.keep("Phone", false)), (None, Err(403)), "an Admin is kept");
        assert_eq!(p.set_role("Nobody", Role::Dj), Err(404));
    }

    /// Requirements: RP-240.
    #[test]
    fn the_first_is_the_admin_and_after_that_the_boxs_own_codes_give_a_volunteer() {
        let mut p = Pairing::fixed().by_way();
        // made before there was anybody: it counts when it is used
        let (mine, later) = (p.link(None, None, 0), p.link(Some("x"), None, 0));
        // what an Admin chose is so for the first too
        let pin = p.pin_as(Role::Viewer, None, 0).0.unwrap();
        assert_eq!(p.pair(&pin, "Board", false, "", true, 0, 0).unwrap().role, Role::Viewer);
        assert_eq!(p.first(), Role::Admin);
        assert_eq!(p.pair_by_link(&mine, "A", true, 0, 0).unwrap().role, Role::Admin);
        assert_eq!(p.pair_by_link(&later, "B", true, 0, 0).unwrap().role, Role::Volunteer);
        let pin = p.pin(0).0.unwrap();
        assert_eq!(p.pair(&pin, "C", false, "", true, 0, 0).unwrap().role, Role::Volunteer);
        // the PIN for a role is another than the box's, one for one screen, and gone with who made it
        let (own, dj) = (p.pin(0).0, p.pin_as(Role::Dj, Some("A"), 0).0);
        assert!(own != dj && p.pin_as(Role::Dj, Some("A"), 1).0 == dj && p.pin(1).0 == own);
        assert_eq!(p.pair(dj.as_ref().unwrap(), "D", false, "", true, 1, 0).unwrap().role, Role::Dj);
        assert_eq!(p.pair(dj.as_ref().unwrap(), "E", false, "", true, 1, 0), Err(PairError::Wrong));
        assert_eq!(p.pin(1).0, own, "the box's stays");
        let (pin, link) = (p.pin_as(Role::Dj, Some("A"), 2).0.unwrap(), p.link(Some("A"), Some(Role::Dj), 2));
        p.set_role("A", Role::Volunteer).unwrap();
        assert_eq!(p.pair(&pin, "E", false, "", true, 3, 0), Err(PairError::Wrong), "who is no Admin lets nobody in");
        assert_eq!(p.pair_by_link(&link, "E", true, 3, 0), Err(PairError::Wrong));
        let pin = p.pin_as(Role::Dj, None, 3).0.unwrap();
        assert_eq!(p.pair(&pin, "E", false, "", true, 3 + PIN_MS, 0), Err(PairError::Wrong), "too old");
    }

    /// Requirements: RP-240.
    #[test]
    fn the_last_admin_is_known() {
        let mut p = Pairing::fixed();
        assert!(!p.last_admin("A"));
        for name in ["A", "B"] {
            let code = p.link(None, Some(Role::Dj), 0);
            p.pair_by_link(&code, name, false, 0, 0).unwrap();
            p.set_role(name, Role::Admin).unwrap();
        }
        assert!(!p.last_admin("A") && !p.last_admin("B"));
        p.set_role("B", Role::Dj).unwrap();
        assert!(p.last_admin("A") && !p.last_admin("B"));
    }

    /// Requirements: RP-240.
    #[test]
    fn devices_from_before_the_roles_get_one() {
        let roles = |box_: bool, screens: Value| {
            let mut p = Pairing::fixed();
            if box_ {
                p = p.by_way();
            }
            assert_eq!(p.load(&json!({"version": 1, "screens": screens}).to_string()), Ok(true), "to be saved with them");
            let json = p.to_json();
            assert_eq!(p.load(&json), Ok(false), "once");
            p.screens().iter().map(|s| (s.role, s.left)).collect::<Vec<_>>()
        };
        let of = |name: &str, more: Value| {
            let mut v = json!({"name": name, "token": "sha256:00", "secure": true, "readonly": false});
            v.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
            v
        };
        use Role::*;
        let (lent, board) = (of("Phone", json!({"left": 100, "paired": 1})), of("Board", json!({"readonly": true, "left": 50})));
        let desk = of("Desk", json!({"way": "password", "paired": 9}));
        assert_eq!(roles(true, json!([lent, board, desk])), [(Dj, None), (Viewer, Some(50)), (Admin, None)]);
        // no Admin among them: who was kept, and paired first
        let kept = |name, at| of(name, json!({"way": "pin", "paired": at}));
        assert_eq!(roles(true, json!([lent, kept("B", 5), kept("A", 3)])), [(Dj, None), (Dj, None), (Admin, None)]);
        assert_eq!(roles(true, json!([lent, board])), [(Dj, None), (Viewer, Some(50))], "the next that pairs at the box is");
        assert_eq!(roles(false, json!([kept("B", 5), of("A", json!({"admin": true}))])), [(Dj, None), (Admin, None)]);
    }

    /// Requirements: RP-240, RP-188.
    #[test]
    fn an_older_engine_gives_nobody_more_than_this_one_did() {
        let mut p = Pairing::fixed();
        for role in [Role::Viewer, Role::Volunteer, Role::Dj] {
            let code = p.link(None, Some(role), 0);
            p.pair_by_link(&code, role.as_str(), false, 0, 0).unwrap();
        }
        p.set_role("dj", Role::Dj).unwrap();
        let v: Value = serde_json::from_str(&p.to_json()).unwrap();
        // what such an engine reads
        assert_eq!(
            v["screens"].as_array().unwrap().iter().map(|s| s["readonly"].as_bool()).collect::<Vec<_>>(),
            [Some(true), Some(true), Some(false)]
        );
        assert!(v["screens"][2].get("admin").is_none());
        // a role that only a newer one knows
        p.load(r#"{"version":1,"screens":[{"name":"Mika","token":"sha256:00","readonly":false,"role":"singer"}]}"#).unwrap();
        assert_eq!(p.screens()[0].role, Role::Viewer);
    }

    fn hashed(s: &str) -> Hashed {
        Hashed { rounds: 1, salt: "00".into(), hash: s.into() }
    }

    /// Whoever has a password of their own, and logs in between the guesses, is closed out as everybody is.
    /// Requirements: RP-239, RP-247.
    #[test]
    fn a_right_password_does_not_hide_the_wrong_ones_at_another() {
        let boxed = || {
            let mut p = Pairing::fixed().by_way();
            p.set_password(Some(hashed("a")), None);
            p.add_user("Anna", Role::Admin, hashed("b")).unwrap();
            p.add_user("Vera", Role::Volunteer, hashed("c")).unwrap();
            p
        };
        for (at, old) in [(None, false), (Some("Anna"), false), (None, true)] {
            let mut p = boxed();
            let guesses = (0..50).take_while(|_| {
                let guessed = p.try_password(at, "X", "a", 0).is_ok();
                // her own, right, as the same address may do at any time
                if old {
                    if p.try_old("Vera", "a", 0).is_ok() {
                        p.knew_old("a");
                    }
                } else if let Ok(is) = p.try_password(Some("Vera"), "Mine", "a", 0) {
                    p.log_in(&is, "Vera", "Mine", None, "a", true, 7).unwrap();
                }
                guessed
            });
            assert_eq!(guesses.count(), TRIES as usize, "{at:?} {old}");
            assert!(p.password_shut("a", 0).0 > 0 && p.password_shut("b", 0).0 == 0);
        }
        // from many addresses it is closed to all, as ever
        let mut p = boxed();
        let guesses = (0..100).take_while(|i| {
            let from = format!("10.0.0.{}", i / 4);
            let guessed = p.try_password(None, "X", &from, 0).is_ok();
            if let Ok(is) = p.try_password(Some("Vera"), "Mine", &from, 0) {
                p.log_in(&is, "Vera", "Mine", None, &from, true, 7).unwrap();
            }
            guessed
        });
        assert_eq!(guesses.count(), TRIES_OF_ALL as usize);

        // a mistake is forgotten after a day, also by one who logs in each day
        let (mut p, day) = (boxed(), FORGET_MS);
        for _ in 1..TRIES {
            p.try_password(Some("Vera"), "X", "a", 1).unwrap();
        }
        for i in 1..4 {
            let is = p.try_password(Some("Vera"), "Mine", "a", i * day / 3).unwrap();
            p.log_in(&is, "Vera", "Mine", None, "a", true, 7).unwrap();
        }
        p.try_password(Some("Vera"), "X", "a", day + 1).unwrap();
        assert_eq!(p.password_shut("a", day + 1).0, 0);

        // right ones alone never close it, also the one that was the fifth; an Admin's clears it
        let mut p = boxed();
        for _ in 1..TRIES {
            p.try_password(None, "X", "a", 0).unwrap();
        }
        for _ in 0..30 {
            let is = p.try_password(Some("Vera"), "Mine", "a", 0).unwrap();
            p.log_in(&is, "Vera", "Mine", None, "a", true, 7).unwrap();
        }
        let is = p.try_password(Some("Anna"), "Hers", "a", 0).unwrap();
        p.log_in(&is, "Anna", "Hers", None, "a", true, 7).unwrap();
        for _ in 1..TRIES {
            p.try_password(None, "X", "a", 0).unwrap();
        }
        assert_eq!(p.password_shut("a", 0), (0, false));
    }

    /// Requirements: RP-247.
    #[test]
    fn a_users_name_has_nothing_unseen_at_its_ends() {
        for name in ["Vera", "Åsa Öst", "Bench 2"] {
            assert!(user_name_ok(name), "{name:?}");
        }
        for name in ["", " ", " Vera", "Vera ", "Vera\u{a0}", "Vera\u{200b}", "\u{feff}Vera", "Ve\tra"] {
            assert!(!user_name_ok(name), "{name:?}");
        }
    }

    /// Requirements: RP-239.
    #[test]
    fn the_password_pairs_and_keeps_and_is_closed_after_wrong_ones_for_itself() {
        let mut p = Pairing::fixed().by_way();
        assert_eq!(p.try_password(None, "Laptop", "a", 0), Err(PairError::Closed), "there is none");
        p.set_password(Some(hashed("a")), None);
        assert_eq!(p.try_password(None, "", "a", 0), Err(PairError::Wrong));
        let is = p.try_password(None, "Laptop", "a", 0).unwrap();
        let t = p.pair_by_password(&is, "Laptop", true, 7).unwrap();
        assert!(p.screen(&t, true).is_some_and(|s| s.left.is_none() && s.way == Some(Way::Password) && s.role == Role::Admin));
        let mut q = Pairing::fixed().by_way();
        q.load(&p.to_json()).unwrap();
        assert!(q.has_password() && q.screens() == p.screens());

        let mut now = 0;
        for minutes in [5, 10, 20, 40, 60, 60] {
            for _ in 0..TRIES {
                assert!(p.try_password(None, "x", "a", now).is_ok());
            }
            assert_eq!((p.try_password(None, "x", "a", now), p.password_shut("a", now).0), (Err(PairError::Closed), minutes * 60_000));
            now += minutes * 60_000;
        }
        assert!(p.pin(now).0.is_some(), "the PIN is as it was");
        // the right one, looked at while others came: open again
        let is = p.try_password(None, "Laptop", "a", now).unwrap();
        for _ in 1..TRIES {
            p.try_password(None, "x", "a", now).unwrap();
        }
        assert!(p.password_shut("a", now).0 > 0);
        assert!(p.pair_by_password(&is, "Laptop", true, 7).is_ok() && p.password_shut("a", now).0 == 0);
        // changed meanwhile
        let is = p.try_password(None, "Laptop", "a", now).unwrap();
        let out = p.set_password(Some(hashed("b")), None);
        assert_eq!(p.pair_by_password(&is, "Laptop", true, 7), Err(PairError::Wrong));
        assert!(out == [("Laptop".to_string(), Some(true))] && p.screens().is_empty(), "who came by the old one is logged out (#925)");
    }
}
