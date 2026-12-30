//! Pairing (#5): which screens may control the server from another computer. No I/O of its own: the hub keeps
//! a [`Pairing`], hands its JSON to the store when it changes, and gives it the time and random bytes.
//!
//! - A screen on the server's own machine (a loopback connection) is trusted and needs none of this.
//! - The server has a 6-digit PIN that changes every [`PIN_MS`], shown in its log and to a trusted or paired
//!   screen (`PAIR`). A PIN pairs one screen and is replaced at once; after [`TRIES`] wrong PINs pairing is
//!   closed, for longer each time ([`Pairing::closes_for`]), so guessing takes years. They are counted over PINs that come and go:
//!   else four for each would never close it (#668).
//! - A screen that gives the PIN (`PAIR pin "name" [READONLY]`) is given a long random token, kept by the
//!   screen and sent with `HELLO … TOKEN token` from then on. The tokens are kept with the name, whether the
//!   screen may change things, and when it was paired and last seen.

use serde::{Deserialize, Serialize};

/// How long a PIN lasts.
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
    pub token: String,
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
}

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
    random: Random,
}

impl Pairing {
    pub fn new(random: Random) -> Pairing {
        Pairing { screens: Vec::new(), pin: None, until: 0, wrong: 0, last_wrong: 0, random }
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
    /// unnoticed.
    pub fn load(&mut self, json: &str) -> Result<(), String> {
        let f: File = serde_json::from_str(json).map_err(|e| format!("the paired screens cannot be read ({e})"))?;
        self.screens = f.screens;
        Ok(())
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

    /// Pair a screen: its token. A screen of the same name paired before is replaced (a tablet paired again).
    pub fn pair(&mut self, pin: &str, name: &str, readonly: bool, now: u64, wall: u64) -> Result<String, PairError> {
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
        if !(1..=60).contains(&name.chars().count()) || name.chars().any(char::is_control) {
            return Err(PairError::Wrong);
        }
        let mut b = [0u8; 32];
        (self.random)(&mut b);
        let token: String = b.iter().map(|x| format!("{x:02x}")).collect();
        self.screens.retain(|s| s.name != name);
        self.screens.push(Screen { name: name.into(), token: token.clone(), readonly, admin: false, paired: wall, last_seen: wall });
        // A PIN pairs one screen.
        self.new_pin(now);
        self.wrong = 0;
        Ok(token)
    }

    /// How long the wrong PINs so far close pairing: 5 minutes, then twice as long each time, at most an hour.
    fn closes_for(&self) -> u64 {
        let times = (self.wrong / TRIES).saturating_sub(1).min(10);
        (PIN_MS << times).min(LONGEST_MS)
    }

    /// The screen this token belongs to.
    pub fn screen(&self, token: &str) -> Option<&Screen> {
        self.screens.iter().find(|s| same(s.token.as_bytes(), token.as_bytes()))
    }

    /// A screen said HELLO with its token.
    pub fn seen(&mut self, name: &str, wall: u64) {
        if let Some(s) = self.screens.iter_mut().find(|s| s.name == name) {
            s.last_seen = wall;
        }
    }

    /// Make a screen an admin, or no longer: 404 when none has that name, 403 for one that may only read.
    pub fn admin(&mut self, name: &str, on: bool) -> Result<(), u16> {
        let s = self.screens.iter_mut().find(|s| s.name == name).ok_or(404u16)?;
        if on && s.readonly {
            return Err(403);
        }
        s.admin = on;
        Ok(())
    }

    /// Forget a screen: false when none has that name.
    pub fn unpair(&mut self, name: &str) -> bool {
        let n = self.screens.len();
        self.screens.retain(|s| s.name != name);
        self.screens.len() != n
    }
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
        let t = p.pair("123456", "Tablet", false, 1_000, 1_766_000_000).unwrap();
        assert_eq!(t.len(), 64);
        assert_eq!(p.screen(&t).unwrap().name, "Tablet");
        assert!(p.screen("nope").is_none());
        assert_ne!(p.pin(2_000).0.as_deref(), Some("123456"), "a new PIN after a pairing");
        assert_eq!(p.pair("123456", "Other", false, 2_000, 0), Err(PairError::Wrong));

        // Kept and read back.
        let mut q = Pairing::fixed();
        q.load(&p.to_json()).unwrap();
        assert_eq!(q.screens(), p.screens());
        assert!(q.load("{").is_err());

        // Paired again under the same name: one screen, the new token.
        let pin = p.pin(3_000).0.unwrap();
        let t2 = p.pair(&pin, "Tablet", true, 3_000, 0).unwrap();
        assert_eq!(p.screens().len(), 1);
        assert!(p.screen(&t).is_none());
        assert!(p.screen(&t2).unwrap().readonly);
        p.seen("Tablet", 42);
        assert_eq!(p.screens()[0].last_seen, 42);
        assert!(p.unpair("Tablet"));
        assert!(!p.unpair("Tablet"));
        assert!(p.screen(&t2).is_none());
    }

    /// Requirements: RP-29.
    #[test]
    fn wrong_pins_close_pairing_for_a_while() {
        let mut p = Pairing::fixed();
        p.set_pin("123456", 0);
        for _ in 0..TRIES {
            assert_eq!(p.pair("000000", "x", false, 10, 0), Err(PairError::Wrong));
        }
        assert_eq!(p.pair("123456", "x", false, 20, 0), Err(PairError::Closed), "even the right PIN");
        assert_eq!(p.pin(20), (None, PIN_MS - 10));
        let (pin, _) = p.pin(PIN_MS + 10);
        assert!(p.pair(&pin.unwrap(), "x", false, PIN_MS + 10, 0).is_ok());
    }

    /// `n` wrong PINs at `now`.
    fn guess(p: &mut Pairing, n: u32, now: u64) {
        for _ in 0..n {
            assert_eq!(p.pair("wrong", "x", false, now, 0), Err(PairError::Wrong));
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
        assert!(p.pair(&pin, "x", false, now, 0).is_ok());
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
        assert_eq!(p.pair("123456", "", false, 0, 0), Err(PairError::Wrong));
        assert_eq!(p.pair("123456", &"x".repeat(61), false, 0, 0), Err(PairError::Wrong));
        assert!(p.pair("123456", "Läktaren", false, 0, 0).is_ok());
    }
}
