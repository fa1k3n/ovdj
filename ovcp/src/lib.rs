//! OV DJ Control Protocol (OVCP), draft 0.1: a CasparCG/AMCP-style text protocol between OV DJ screens and
//! OV DJ Engine. The spec is the "OV DJ Control Protocol (OVCP) specification" doc.
//!
//! Three layers, kept apart (the handover's main point):
//! - [`core`]: lanes, what they hold and the mixer levels. It takes a command, the time and the state, and gives a reply,
//!   events and audio instructions. No network, disk or sound.
//! - [`line`] and [`hub`]: lines to commands, and replies and events to lines; who is subscribed, `seq`, `REQ`
//!   replies remembered for a resend. Still no I/O: the hub is handed lines and the time, and gives lines back.
//! - Edges, outside this library's core: [`server`] (TCP and WebSocket, feature `server`), [`sound`] (the audio
//!   engine; rodio with feature `sound`), the media scanner ([`media`], feature `media`), the OVR fetcher
//!   ([`feed_fetch`], feature `ovr`; [`ovr`] is its pure parser), and Spotify ([`spotify_edge`], feature `spotify`;
//!   the hub's side is its jobs), and what the computer says of itself (`vitals`, feature `server`; [`health`] is its pure half). Each can be replaced by a fake, as [`script`] and the sound tests do.

pub mod audio;
pub mod automation;
#[cfg(feature = "server")]
pub mod awake;
pub mod check;
#[cfg(feature = "server")]
pub mod config;
pub mod core;
#[cfg(feature = "sound")]
pub mod desks;
pub mod disk;
pub mod door;
pub mod feed;
#[cfg(feature = "ovr")]
pub mod feed_fetch;
pub mod game;
pub mod gametype;
pub mod genius;
pub mod grid;
#[cfg(feature = "server")]
pub mod handle;
pub mod health;
pub mod html;
pub mod hub;
pub mod instance;
#[cfg(all(unix, feature = "server"))]
pub mod kit;
mod lately;
pub mod line;
pub mod loan;
#[cfg(all(feature = "server", feature = "sound"))]
pub mod loudness;
#[cfg(feature = "mcp")]
pub mod mcp;
#[cfg(feature = "media")]
pub mod media;
#[cfg(feature = "sound")]
pub mod mic;
#[cfg(feature = "notice")]
pub mod notice;
pub mod ovr;
pub mod pair;
#[cfg(feature = "server")]
pub mod password;
pub mod playlog;
pub mod ports;
pub mod profixio;
pub mod qr;
#[cfg(feature = "server")]
pub mod scoreboard;
pub mod script;
#[cfg(feature = "server")]
pub mod secure;
mod seldom;
#[cfg(feature = "server")]
pub mod server;
pub mod sound;
#[cfg(feature = "sound")]
pub mod speakers;
pub mod spectrum;
#[cfg(feature = "spotify")]
pub mod spotify_edge;
pub mod state;
#[cfg(all(feature = "server", feature = "sound"))]
pub mod tempo;
pub mod venues;
#[cfg(feature = "server")]
pub mod vitals;
pub mod watch;
#[cfg(all(feature = "server", feature = "sound"))]
pub mod wave;
mod why;
pub mod words;

/// The protocol version that HELLO accepts.
pub const PROTOCOL: &str = "0.1";
/// What VERSION and HELLO report.
pub const SERVER: &str = "OV DJ 0.1";
