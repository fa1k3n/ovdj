//! RinkDJ's Stream Deck XL (requirements/04-sd-stream-deck.md).
//!
//! - `face`: what a key shows ([`KeyFace`]), and what the device thread is given ([`Frame`]) and gives back ([`Event`]).
//! - `render` and `device` (feature `device`): the key pictures and the deck on USB. The engine uses them for its own
//!   deck until #23 retires it; `rinkdj-deck` uses them too.
//! - `rcp`, `keys`, `config` and `helper` (feature `helper`): `rinkdj-deck`, the helper that drives the deck as an
//!   ordinary RCP client.

pub mod face;

#[cfg(feature = "device")]
pub mod device;
#[cfg(feature = "device")]
pub mod render;

#[cfg(feature = "helper")]
pub mod config;
#[cfg(feature = "helper")]
pub mod helper;
#[cfg(feature = "helper")]
pub mod keys;
#[cfg(feature = "helper")]
pub mod rcp;

pub use face::{COLS, Event, Frame, ICONS, KEYS, KeyFace, ROWS, SKINS, mmss};
