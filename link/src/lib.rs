//! What both ends of the sound over the network need (#90, #158): the kinds of messages on `/sound`, the buffer between the
//! network and a sound card, and the card itself.

pub mod buffer;
pub mod card;

/// The kinds of binary messages on `/sound`: a kind (a byte), a number (4 bytes, the low one first), and what it carries.
pub mod kind {
    /// Server to desk: packet `number` of the headphones' mix, its Opus (48 kHz, both sides, 20 ms).
    pub const LISTEN: u8 = 1;
    /// Desk to server: packet `number` of the headphones' mix has come.
    pub const HAS: u8 = 2;
    /// Desk to server: packet `number` of the voice, its Opus (48 kHz, one side, 10 ms).
    pub const VOICE: u8 = 3;
    /// Server to desk: voice packet `number` has come, and how long until it is heard (4 bytes, µs).
    pub const HEARD: u8 = 4;
}

/// Opus' rate, which everything here goes by.
pub const RATE: u32 = 48_000;

/// A message.
pub fn message(kind: u8, number: u32, what: &[u8]) -> Vec<u8> {
    let mut m = Vec::with_capacity(5 + what.len());
    m.push(kind);
    m.extend(number.to_le_bytes());
    m.extend(what);
    m
}

/// A message's kind, number and what it carries.
pub fn parse(m: &[u8]) -> Option<(u8, u32, &[u8])> {
    let [kind, a, b, c, d, what @ ..] = m else { return None };
    Some((*kind, u32::from_le_bytes([*a, *b, *c, *d]), what))
}
