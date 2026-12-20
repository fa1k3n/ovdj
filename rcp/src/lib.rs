//! RinkDJ Control Protocol (RCP), draft 0.1: a CasparCG/AMCP-style text protocol between RinkDJ screens and
//! the RinkDJ server. The spec is the "RinkDJ Control Protocol (RCP) specification" doc.
//!
//! Three layers, kept apart (the handover's main point):
//! - [`core`]: lanes, queues and the mixer levels. It takes a command, the time and the state, and gives a reply,
//!   events and audio instructions. No network, disk or sound.
//! - [`line`] and [`hub`]: lines to commands, and replies and events to lines; who is subscribed, `seq`, `REQ`
//!   replies remembered for a resend. Still no I/O: the hub is handed lines and the time, and gives lines back.
//! - Edges, outside this library's core: [`server`] (TCP and WebSocket, feature `server`), [`sound`] (the audio
//!   engine; rodio with feature `sound`), the OVR fetcher ([`ovr_fetch`], feature
//!   `ovr`; [`ovr`] is its pure parser), Spotify ([`spotify_edge`], feature `spotify`; the hub's side is its
//!   jobs), and later the media scanner. Each can be replaced by a fake, as
//!   [`script`] and the sound tests do.

pub mod core;
pub mod game;
pub mod hub;
pub mod line;
pub mod ovr;
#[cfg(feature = "ovr")]
pub mod ovr_fetch;
pub mod script;
#[cfg(feature = "server")]
pub mod server;
pub mod sound;
#[cfg(feature = "spotify")]
pub mod spotify_edge;

/// The protocol version that HELLO accepts.
pub const PROTOCOL: &str = "0.1";
/// What VERSION and HELLO report.
pub const SERVER: &str = "RinkDJ 0.1";
