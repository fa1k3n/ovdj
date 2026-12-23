//! The names people see (#254). They are written once, in `clients/ovcp-web/names.js`. What programs read (OVCP's own words,
//! packages, services, folders, a kit's Wi-Fi) does not use them, and stays when they change.

/// The product, such as in "Connecting to …".
pub const PRODUCT: &str = env!("OVDJ_PRODUCT");
/// The product, written out.
pub const LONG_NAME: &str = env!("OVDJ_LONG_NAME");
/// The protocol the screens and the server speak (#307).
pub const PROTOCOL: &str = env!("OVDJ_PROTOCOL");
/// What this is on a computer: the server with everything it plays.
pub const ENGINE: &str = concat!(env!("OVDJ_PRODUCT"), " Engine");

mod message;
pub use message::Message;
