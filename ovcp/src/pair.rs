//! Pairing (#5): which screens may control the server from another computer. No I/O of its own: the hub keeps
//! a [`Pairing`], hands its JSON to the store when it changes, and gives it the time and random bytes.
//!
//! - A screen on the server's own machine (a loopback connection) is trusted and needs none of this.
//! - The server has a 6-digit PIN that changes every [`PIN_MS`], shown in its log (not on a kit) and to a trusted or paired
//!   screen (`PAIR`). A PIN pairs one screen and is replaced at once; after [`TRIES`] wrong PINs pairing is
//!   closed, for longer each time ([`Pairing::closes_for`]), so guessing takes years. They are counted over PINs that come and go:
//!   else four for each would never close it (#668).
//! - A screen that gives the PIN (`PAIR pin "name" [READONLY]`) is given a long random token, kept by the
//!   screen and sent with `HELLO … TOKEN token` from then on. Kept are its SHA-256 (#667: whoever reads the file cannot
//!   log in with it), the name, whether the screen may change things, and when it was paired and last seen.
//! - A link (#764, `PAIR LINK`) pairs one screen without a PIN: its code is given in the PIN's place. It is too long to guess, so a wrong one
//!   is not counted, and it works also while wrong PINs have closed pairing. It is gone after [`PIN_MS`], when it is used, when its maker
//!   makes another or is forgotten, when it came in plain text over somebody
//!   else's network, and at a restart. It never takes another screen's name.
//! - On a box, where some ways in are encrypted and others not (#664), a token is good only for the kind of way it was given on
//!   ([`Pairing::by_way`]): one that went in plain text on the box's own Wi-Fi opens nothing on somebody else's network. A screen that is used
//!   on both has a token for each, under one name; it is listed once, and forgotten as one.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::line::CODE;

/// How long a PIN lasts, and a link's code.
pub const PIN_MS: u64 = 5 * 60_000;
/// Wrong PINs before pairing closes.
pub const TRIES: u32 = 5;
/// The longest that pairing is closed: whoever is to be let in waits no longer than this for somebody who guesses.
const LONGEST_MS: u64 = 60 * 60_000;
/// The wrong PINs are forgotten when a screen has paired, and after this long without one.
const FORGET_MS: u64 = 24 * 60 * 60_000;

/// What a screen may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// Not paired: HELLO, PAIR, PING, VERSION and BYE.
    None,
    /// A scoreboard: also everything that changes nothing (SUBSCRIBE, INFO, lists).
    ReadOnly,
    /// Everything.
    Full,
}

impl Access {
    pub fn as_str(self) -> &'static str {
        match self {
            Access::None => "none",
            Access::ReadOnly => "readonly",
            Access::Full => "full",
        }
    }
}

/// A paired screen, as kept on disk.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Screen {
    pub name: String,
    /// Of its token, as [`kept`] makes it. Files from before #667 have the token itself.
    #[serde(rename = "token")]
    key: String,
    #[serde(default)]
    pub readonly: bool,
    /// It may read the play log, and what else needs it (#232): given by `ADMIN`, never by pairing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub admin: bool,
    /// Unix seconds.
    #[serde(default)]
    pub paired: u64,
    #[serde(default)]
    pub last_seen: u64,
    /// Its token was given over an encrypted connection. None: by an engine that made no difference.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    secure: Option<bool>,
    /// The screen whose link let it in (#764). None: a PIN, or the box's own display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
}

/// A link that nobody has used yet.
struct Link {
    code: String,
    until: u64,
    /// The screen that made it; None: one on the server's own machine.
    by: Option<String>,
    readonly: bool,
}

/// What a link's code gave.
#[derive(Debug, PartialEq)]
pub struct ByLink {
    pub name: String,
    pub token: String,
    pub readonly: bool,
    pub by: Option<String>,
}

/// The letters and digits of a code: 32 that are not taken for one another.
const LETTERS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Debug, Default, Serialize, Deserialize)]
struct File {
    version: u32,
    screens: Vec<Screen>,
}

/// Random bytes: the operating system's in the server, a fixed sequence in tests.
pub type Random = Box<dyn FnMut(&mut [u8]) + Send>;

/// Why `PAIR pin name` was refused: the reply's code.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PairError {
    /// 403: a wrong PIN, or a name that is not 1–60 characters.
    Wrong,
    /// 503: pairing is closed after too many wrong PINs, for a while.
    Closed,
}

impl PairError {
    pub fn code(self) -> u16 {
        match self {
            PairError::Wrong => 403,
            PairError::Closed => 503,
        }
    }
}

pub struct Pairing {
    screens: Vec<Screen>,
    /// The PIN and until when (hub ms); None while closed.
    pin: Option<String>,
    until: u64,
    /// Wrong PINs since a screen paired, and when the last one came.
    wrong: u32,
    last_wrong: u64,
    links: Vec<Link>,
    random: Random,
    by_way: bool,
}

impl Pairing {
    pub fn new(random: Random) -> Pairing {
        Pairing { screens: Vec::new(), pin: None, until: 0, wrong: 0, last_wrong: 0, links: Vec::new(), random, by_way: false }
    }

    /// A token is good only for the kind of way it was given on, encrypted or not. Screens from before that are forgotten: what was sent in
    /// plain text on somebody else's network may have been heard.
    pub fn by_way(mut self) -> Pairing {
        self.by_way = true;
        self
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
        self.screens = f.screens;
        let mut old = false;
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
        Ok(old)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&File { version: 1, screens: self.screens.clone() }).expect("the screens as JSON")
    }

    pub fn screens(&self) -> &[Screen] {
        &self.screens
    }

    fn new_pin(&mut self, now: u64) {
        let mut b = [0u8; 4];
        // Without bias: draw again above the last whole million.
        let n = loop {
            (self.random)(&mut b);
            let n = u32::from_le_bytes(b);
            if n < 4_294_000_000 {
                break n % 1_000_000;
            }
        };
        self.pin = Some(format!("{n:06}"));
        self.until = now + PIN_MS;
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
        self.wrong = 0;
    }

    /// Pair a screen, over an encrypted connection or not: its token. A screen of the same name paired before is replaced (a tablet paired again).
    pub fn pair(&mut self, pin: &str, name: &str, readonly: bool, secure: bool, now: u64, wall: u64) -> Result<String, PairError> {
        let (current, _) = self.pin(now);
        let Some(current) = current else { return Err(PairError::Closed) };
        if !same(pin.as_bytes(), current.as_bytes()) {
            if now >= self.last_wrong + FORGET_MS {
                self.wrong = 0;
            }
            self.wrong = self.wrong.saturating_add(1);
            self.last_wrong = now;
            if self.wrong.is_multiple_of(TRIES) {
                self.pin = None;
                self.until = now + self.closes_for();
            }
            return Err(PairError::Wrong);
        }
        if !name_ok(name) {
            return Err(PairError::Wrong);
        }
        let way = self.by_way.then_some(secure);
        self.screens.retain(|s| s.name != name || s.secure != way);
        self.links.retain(|l| l.by.as_deref() != Some(name));
        let token = self.add(name, readonly, None, secure, wall);
        // A PIN pairs one screen.
        self.new_pin(now);
        self.wrong = 0;
        Ok(token)
    }

    /// A screen more, and its token.
    fn add(&mut self, name: &str, readonly: bool, by: Option<String>, secure: bool, wall: u64) -> String {
        let mut b = [0u8; 32];
        (self.random)(&mut b);
        let token: String = b.iter().map(|x| format!("{x:02x}")).collect();
        let secure = self.by_way.then_some(secure);
        self.screens.push(Screen { name: name.into(), key: kept(&token), readonly, admin: false, paired: wall, last_seen: wall, secure, by });
        token
    }

    /// The code of a new link, instead of the one that this screen made before.
    pub fn link(&mut self, by: Option<&str>, readonly: bool, now: u64) -> String {
        self.links.retain(|l| l.by.as_deref() != by && now < l.until);
        let mut b = [0u8; CODE];
        (self.random)(&mut b);
        let code: String = b.iter().map(|x| LETTERS[usize::from(x % 32)] as char).collect();
        self.links.push(Link { code: code.clone(), until: now + PIN_MS, by: by.map(Into::into), readonly });
        code
    }

    /// Somebody may have heard this link's code: it is good no more. Whether there was such a link.
    pub fn spoil(&mut self, code: &str) -> bool {
        let (code, n) = (code.to_ascii_uppercase(), self.links.len());
        self.links.retain(|l| !same(l.code.as_bytes(), code.as_bytes()));
        self.links.len() < n
    }

    /// Pair a screen with a link's code. A name that another has gets a number.
    pub fn pair_by_link(&mut self, code: &str, name: &str, secure: bool, now: u64, wall: u64) -> Result<ByLink, PairError> {
        self.links.retain(|l| now < l.until);
        let code = code.to_ascii_uppercase();
        let at = self.links.iter().position(|l| same(l.code.as_bytes(), code.as_bytes())).ok_or(PairError::Wrong)?;
        if !name_ok(name) {
            return Err(PairError::Wrong);
        }
        let Link { by, readonly, .. } = self.links.remove(at);
        let taken = |n: &str| self.screens.iter().any(|s| s.name.to_lowercase() == n.to_lowercase());
        let numbered = |i: u32| {
            let end = format!(" {i}");
            name.chars().take(LONGEST_NAME - end.len()).chain(end.chars()).collect::<String>()
        };
        let name = if taken(name) { (2..).map(numbered).find(|n| !taken(n)).expect("a number that is free") } else { name.to_string() };
        let token = self.add(&name, readonly, by.clone(), secure, wall);
        Ok(ByLink { name, token, readonly, by })
    }

    /// How long the wrong PINs so far close pairing: 5 minutes, then twice as long each time, at most an hour.
    fn closes_for(&self) -> u64 {
        let times = (self.wrong / TRIES).saturating_sub(1).min(10);
        (PIN_MS << times).min(LONGEST_MS)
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
        }
    }

    /// Make a screen an admin, or no longer: 404 when none has that name, 403 for one that may only read.
    pub fn admin(&mut self, name: &str, on: bool) -> Result<(), u16> {
        let mut r = Err(404);
        for s in self.screens.iter_mut().filter(|s| s.name == name) {
            if on && s.readonly {
                r = r.or(Err(403));
            } else {
                s.admin = on;
                r = Ok(());
            }
        }
        r
    }

    /// The screens, each once: one that has paired on both kinds of way may do what it may on either, and was seen when it was last.
    pub fn listed(&self) -> Vec<Screen> {
        let mut all: Vec<Screen> = Vec::new();
        for s in &self.screens {
            match all.iter_mut().find(|a| a.name == s.name) {
                None => all.push(s.clone()),
                Some(a) => {
                    a.readonly &= s.readonly;
                    a.admin |= s.admin;
                    if s.paired >= a.paired {
                        (a.paired, a.by) = (s.paired, s.by.clone());
                    }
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
        self.links.retain(|l| l.by.as_deref() != Some(name));
        self.screens.len() != n
    }
}

const LONGEST_NAME: usize = 60;

fn name_ok(name: &str) -> bool {
    (1..=LONGEST_NAME).contains(&name.chars().count()) && !name.chars().any(char::is_control)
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
        let t = p.pair("123456", "Tablet", false, false, 1_000, 1_766_000_000).unwrap();
        assert_eq!(t.len(), 64);
        assert_eq!(p.screen(&t, false).unwrap().name, "Tablet");
        assert!(p.screen("nope", false).is_none());
        assert_ne!(p.pin(2_000).0.as_deref(), Some("123456"), "a new PIN after a pairing");
        assert_eq!(p.pair("123456", "Other", false, false, 2_000, 0), Err(PairError::Wrong));

        // Kept and read back.
        let mut q = Pairing::fixed();
        q.load(&p.to_json()).unwrap();
        assert_eq!(q.screens(), p.screens());
        assert!(q.load("{").is_err());

        // Paired again under the same name: one screen, the new token.
        let pin = p.pin(3_000).0.unwrap();
        let t2 = p.pair(&pin, "Tablet", true, false, 3_000, 0).unwrap();
        assert_eq!(p.screens().len(), 1);
        assert!(p.screen(&t, false).is_none());
        assert!(p.screen(&t2, false).unwrap().readonly);
        p.seen("Tablet", false, 42);
        assert_eq!(p.screens()[0].last_seen, 42);
        assert!(p.unpair("Tablet"));
        assert!(!p.unpair("Tablet"));
        assert!(p.screen(&t2, false).is_none());
    }

    /// Requirements: RP-30.
    #[test]
    fn the_file_has_no_token_and_one_from_before_still_lets_its_screen_in() {
        let mut p = Pairing::fixed();
        p.set_pin("123456", 0);
        let t = p.pair("123456", "Tablet", false, false, 0, 0).unwrap();
        let file = p.to_json();
        assert!(!file.contains(&t));
        // what the file has is no token
        let key = p.screens()[0].key.clone();
        assert!(file.contains(&key));
        assert!(p.screen(&key, false).is_none() && p.screen(key.trim_start_matches(HASHED), false).is_none());

        let old = r#"{"version":1,"screens":[{"name":"Desk","token":"00aa11","admin":true},{"name":"Phone","token":"22bb33","readonly":true}]}"#;
        assert_eq!(p.load(old), Ok(true));
        assert!(p.screen("00aa11", false).is_some_and(|s| s.name == "Desk" && s.admin));
        assert!(p.screen("22bb33", false).is_some_and(|s| s.name == "Phone" && s.readonly));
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
            tokens.push(p.pair(&pin, name, false, secure, 0, 0).unwrap());
        }
        let json = p.to_json();
        assert_eq!(p.load(&json), Ok(false));
        assert!(p.screen(&tokens[0], false).is_some() && p.screen(&tokens[0], true).is_none());
        assert!(p.screen(&tokens[1], true).is_some() && p.screen(&tokens[1], false).is_none());
    }

    /// Requirements: RP-232.
    #[test]
    fn a_phone_that_is_used_on_both_networks_pairs_once_on_each() {
        let mut p = Pairing::fixed().by_way();
        let pair = |p: &mut Pairing, readonly, secure, wall| {
            let pin = p.pin(0).0.unwrap();
            p.pair(&pin, "Phone", readonly, secure, 0, wall).unwrap()
        };
        let own = pair(&mut p, false, false, 1);
        p.admin("Phone", true).unwrap();
        let venue = pair(&mut p, true, true, 2);
        assert!(p.screen(&own, false).is_some_and(|s| s.admin), "the first stays as it was");
        assert!(p.screen(&venue, true).is_some_and(|s| s.readonly && !s.admin), "and gives the other no rights");
        p.seen("Phone", false, 9);
        let all = p.listed();
        assert_eq!(all.len(), 1);
        assert_eq!((all[0].readonly, all[0].admin, all[0].paired, all[0].last_seen), (false, true, 2, 9));
        // again on the same kind of way: the one before is gone, there only
        let again = pair(&mut p, false, true, 3);
        assert!(p.screen(&venue, true).is_none() && p.screen(&again, true).is_some() && p.screen(&own, false).is_some());
        // it is one device to whoever takes it away
        assert!(p.unpair("Phone"));
        assert!(p.screens().is_empty());
    }

    /// Requirements: RP-29.
    #[test]
    fn wrong_pins_close_pairing_for_a_while() {
        let mut p = Pairing::fixed();
        p.set_pin("123456", 0);
        for _ in 0..TRIES {
            assert_eq!(p.pair("000000", "x", false, false, 10, 0), Err(PairError::Wrong));
        }
        assert_eq!(p.pair("123456", "x", false, false, 20, 0), Err(PairError::Closed), "even the right PIN");
        assert_eq!(p.pin(20), (None, PIN_MS - 10));
        let (pin, _) = p.pin(PIN_MS + 10);
        assert!(p.pair(&pin.unwrap(), "x", false, false, PIN_MS + 10, 0).is_ok());
    }

    /// `n` wrong PINs at `now`.
    fn guess(p: &mut Pairing, n: u32, now: u64) {
        for _ in 0..n {
            assert_eq!(p.pair("wrong", "x", false, false, now, 0), Err(PairError::Wrong));
        }
    }

    /// Requirements: RP-226.
    #[test]
    fn each_time_wrong_pins_close_pairing_it_is_for_longer() {
        let mut p = Pairing::fixed();
        let mut now = 0;
        for minutes in [5, 10, 20, 40, 60, 60] {
            guess(&mut p, TRIES, now);
            assert_eq!(p.pin(now), (None, minutes * 60_000));
            now += minutes * 60_000;
            assert!(p.pin(now).0.is_some());
        }
        // a screen that pairs, or a day without a wrong one: from the start again
        let pin = p.pin(now).0.unwrap();
        assert!(p.pair(&pin, "x", false, false, now, 0).is_ok());
        for wait in [0, FORGET_MS] {
            now += wait;
            guess(&mut p, TRIES, now);
            assert_eq!(p.pin(now), (None, PIN_MS));
        }
    }

    /// Requirements: RP-226.
    #[test]
    fn a_few_wrong_pins_for_each_pin_close_pairing_too() {
        let mut p = Pairing::fixed();
        guess(&mut p, TRIES - 1, 0);
        assert!(p.pin(PIN_MS).0.is_some());
        guess(&mut p, 1, PIN_MS);
        assert_eq!(p.pin(PIN_MS), (None, PIN_MS));
    }

    /// Requirements: RP-29.
    #[test]
    fn a_name_is_one_to_sixty_characters() {
        let mut p = Pairing::fixed();
        p.set_pin("123456", 0);
        assert_eq!(p.pair("123456", "", false, false, 0, 0), Err(PairError::Wrong));
        assert_eq!(p.pair("123456", &"x".repeat(61), false, false, 0, 0), Err(PairError::Wrong));
        assert!(p.pair("123456", "Läktaren", false, false, 0, 0).is_ok());
    }

    /// Requirements: RP-233.
    #[test]
    fn a_link_pairs_one_screen_and_says_whose_it_was() {
        let mut p = Pairing::fixed();
        let code = p.link(Some("Laptop"), false, 0);
        assert!(crate::line::is_code(&code) && code.bytes().all(|b| LETTERS.contains(&b)), "{code}");
        let a = p.pair_by_link(&code.to_lowercase(), "iPhone", false, 1, 7).unwrap();
        assert_eq!((a.name.as_str(), a.readonly, a.by.as_deref()), ("iPhone", false, Some("Laptop")));
        assert_eq!(p.screen(&a.token, false).unwrap().by.as_deref(), Some("Laptop"));
        assert_eq!(p.pair_by_link(&code, "iPhone", false, 2, 7), Err(PairError::Wrong), "one screen");
        // the name of another is never taken, and the code says whether it may only read
        let code = p.link(None, true, 3);
        let b = p.pair_by_link(&code, "iphone", false, 4, 7).unwrap();
        assert_eq!((b.name.as_str(), b.readonly, b.by), ("iphone 2", true, None));
        assert!(p.screen(&a.token, false).is_some());
        let long = "x".repeat(60);
        for want in [long.clone(), "x".repeat(58) + " 2"] {
            let code = p.link(None, false, 5);
            assert_eq!(p.pair_by_link(&code, &long, false, 5, 7).unwrap().name, want);
        }
    }

    /// Requirements: RP-233.
    #[test]
    fn a_link_is_gone_when_it_is_old_or_its_maker_makes_another_or_is_forgotten() {
        let mut p = Pairing::fixed();
        let old = p.link(Some("Laptop"), false, 0);
        assert_eq!(p.pair_by_link(&old, "x", false, PIN_MS, 0), Err(PairError::Wrong));
        let (first, other) = (p.link(Some("Laptop"), false, 0), p.link(Some("Tablet"), false, 0));
        let second = p.link(Some("Laptop"), false, 1);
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
        guess(&mut p, TRIES, 0);
        assert!(p.pin(0).0.is_none());
        let code = p.link(None, false, 0);
        assert_eq!(p.pair_by_link(&code, "", false, 0, 0), Err(PairError::Wrong));
        assert!(p.pair_by_link(&code, "x", false, 0, 0).is_ok(), "a bad name did not use it up");
        assert!(p.pin(0).0.is_none(), "it opens nothing for those who guess PINs");
    }
}
