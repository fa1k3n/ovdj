//! The Stream Deck XL itself (SD-01, SD-06, SD-07), on a thread of its own: it finds the deck, shows the keys
//! its owner (the engine, or rinkdj-deck) gives it, and sends key presses back. Without a deck it looks again every two seconds.

use std::sync::Arc;
use std::time::Duration;

use elgato_streamdeck::info::Kind;
use elgato_streamdeck::{DeviceStateUpdate, StreamDeck, StreamDeckError, list_devices, new_hidapi, refresh_device_list};
use tokio::sync::{mpsc, watch};

use crate::face::{Event, Frame, KeyFace};
use crate::render;

/// How often to look for a deck that isn't there.
const LOOK: Duration = Duration::from_secs(2);
/// How long a read waits for a key before the pictures are brought up to date.
const POLL: Duration = Duration::from_millis(20);

/// Start the deck thread. It stops when its owner stops listening to it.
pub fn start(frames: watch::Receiver<Frame>, events: mpsc::UnboundedSender<Event>) {
    if let Err(e) = std::thread::Builder::new().name("deck".into()).spawn(move || run(frames, events)) {
        tracing::warn!("no Stream Deck thread: {e}");
    }
}

fn is_xl(k: &Kind) -> bool {
    matches!(k, Kind::Xl | Kind::XlV2 | Kind::XlV2Module)
}

fn run(mut frames: watch::Receiver<Frame>, events: mpsc::UnboundedSender<Event>) {
    let mut hid = match new_hidapi() {
        Ok(h) => h,
        Err(e) => {
            tracing::warn!("Stream Deck: cannot use USB HID ({e}); the deck is off");
            return;
        }
    };
    let mut told = false;
    while !events.is_closed() {
        if let Err(e) = refresh_device_list(&mut hid) {
            tracing::debug!("Stream Deck: cannot list devices: {e}");
        }
        if let Some((kind, serial)) = list_devices(&hid).into_iter().find(|(k, _)| is_xl(k)) {
            match StreamDeck::connect(&hid, kind, &serial) {
                Ok(d) => {
                    told = false;
                    tracing::info!("Stream Deck {kind:?} connected ({serial})");
                    let _ = events.send(Event::Connected(true));
                    // the crate's get_reader wants an Arc, though the deck stays on this thread
                    #[allow(clippy::arc_with_non_send_sync)]
                    let why = serve(Arc::new(d), &mut frames, &events);
                    let _ = events.send(Event::Connected(false));
                    tracing::info!("Stream Deck gone: {why}");
                }
                Err(e) if !told => {
                    // Usually permissions: the udev rule (packaging/60-rinkdj-streamdeck.rules) is missing.
                    tracing::warn!("Stream Deck found but cannot be opened: {e}");
                    told = true;
                }
                Err(_) => {}
            }
        }
        std::thread::sleep(LOOK);
    }
}

/// Show the keys and read presses until the deck goes away. Returns why it stopped.
fn serve(d: Arc<StreamDeck>, frames: &mut watch::Receiver<Frame>, events: &mpsc::UnboundedSender<Event>) -> String {
    let reader = d.get_reader();
    let n = d.kind().key_count() as usize;
    let mut shown: Vec<Option<KeyFace>> = vec![None; n];
    let mut skin = String::new();
    let mut bright = None;
    let r: Result<(), StreamDeckError> = (|| loop {
        if events.is_closed() {
            return Ok(());
        }
        let f = frames.borrow_and_update().clone();
        if bright != Some(f.brightness) {
            d.set_brightness(f.brightness)?;
            bright = Some(f.brightness);
        }
        if f.skin != skin {
            shown.iter_mut().for_each(|s| *s = None);
            skin = f.skin.clone();
        }
        let mut changed = false;
        for (i, face) in f.keys.iter().enumerate().take(n) {
            if shown[i].as_ref() != Some(face) {
                d.set_button_image(i as u8, image::DynamicImage::ImageRgba8(render::image(face, &skin)))?;
                shown[i] = Some(face.clone());
                changed = true;
            }
        }
        if changed {
            d.flush()?;
        }
        for u in reader.read(Some(POLL))? {
            match u {
                DeviceStateUpdate::ButtonDown(k) => {
                    let _ = events.send(Event::Key { key: k as usize, down: true });
                }
                DeviceStateUpdate::ButtonUp(k) => {
                    let _ = events.send(Event::Key { key: k as usize, down: false });
                }
                _ => {}
            }
        }
    })();
    match r {
        Ok(()) => "its owner stops".into(),
        Err(e) => e.to_string(),
    }
}
