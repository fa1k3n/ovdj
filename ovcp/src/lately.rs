//! Devices that have just paired (#1024). When the connection ends before the answer is there, the PIN is spent and the device has no token:
//! the same line again, word for word and from the same address, gets the same answer, for as long as any reply is remembered.

struct One {
    req: String,
    /// The line without its `REQ`: the PIN or the code, and the name.
    text: String,
    from: String,
    secure: bool,
    token: String,
    lines: Vec<String>,
    at: u64,
}

/// Who has, and for how long that is remembered, ms.
pub struct Lately(Vec<One>, u64);

impl Lately {
    pub fn new(ms: u64) -> Lately {
        Lately(Vec::new(), ms)
    }

    /// A device has paired with this line, and is answered so: the token is in the answer.
    pub fn keep(&mut self, req: &str, text: &str, from: &str, secure: bool, lines: &[String], at: u64) {
        let token = lines.last().and_then(|l| serde_json::from_str::<serde_json::Value>(l).ok()).and_then(|v| Some(v["token"].as_str()?.to_string()));
        if let Some(token) = token {
            self.0.push(One { req: req.into(), text: text.into(), from: from.into(), secure, token, lines: lines.to_vec(), at });
        }
    }

    /// The token and the answer of the one that paired with this very line.
    pub fn answer(&self, req: &str, text: &str, from: &str, secure: bool, now: u64) -> Option<(String, Vec<String>)> {
        let same = |o: &&One| o.req == req && o.text == text && o.from == from && o.secure == secure && now.saturating_sub(o.at) < self.1;
        self.0.iter().find(same).map(|o| (o.token.clone(), o.lines.clone()))
    }

    pub fn forget_old(&mut self, now: u64) {
        let ms = self.1;
        self.0.retain(|o| now.saturating_sub(o.at) < ms);
    }
}
