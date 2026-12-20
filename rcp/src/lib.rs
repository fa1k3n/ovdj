//! RinkDJ Control Protocol (RCP), draft 0.1: a CasparCG/AMCP-style text protocol between RinkDJ screens and
//! the RinkDJ server. The spec is the "RinkDJ Control Protocol (RCP) specification" doc.
//!
//! Three layers, kept apart (the handover's main point):
//! - [`core`]: lanes, queues and the mixer levels. It takes a command, the time and the state, and gives a reply,
//!   events and audio instructions. No network, disk or sound.
//! - [`line`] and [`hub`]: lines to commands, and replies and events to lines; who is subscribed, `seq`, `REQ`
//!   replies remembered for a resend. Still no I/O: the hub is handed lines and the time, and gives lines back.
//! - Edges, outside this library's core: the TCP server (`rinkdj-rcp`, feature `server`), and later WebSocket,
//!   the real audio engine, the media scanner, and the OVR fetcher ([`ovr_fetch`], feature `ovr`; [`ovr`] is
//!   its pure parser). Each can be replaced by a fake, as [`script`] does.

pub mod core;
pub mod game;
pub mod hub;
pub mod line;
pub mod ovr;
#[cfg(feature = "ovr")]
pub mod ovr_fetch;
pub mod script;

/// The protocol version that HELLO accepts.
pub const PROTOCOL: &str = "0.1";
/// What VERSION and HELLO report.
pub const SERVER: &str = "RinkDJ 0.1";
