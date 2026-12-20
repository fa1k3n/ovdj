//! The engine's keys as pictures (SD-04, SD-07, SD-10): the demo game's layout drawn by the shared renderer.

use crate::deck::SKINS;
use crate::deck::layout::{self, faces};
use crate::demo;
use rinkdj_deck::render::{SIZE, image, pixmap, png, skin, tiny_skia};

fn px(pm: &tiny_skia::Pixmap, x: u32, y: u32) -> [u8; 3] {
    let p = pm.pixel(x, y).unwrap().demultiply();
    [p.red(), p.green(), p.blue()]
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 2)
}

#[test]
fn slot_keys_render_in_their_colours() {
    let g = demo::game(None);
    let k = faces(&g);
    for name in SKINS {
        let sk = skin(name);
        let home = pixmap(&k[0], name);
        assert!(near(px(&home, 48, 9), sk.rgb("home")), "{name}: the home goal key has the home colour on top");
        assert!(near(px(&home, 6, 50), sk.rgb("panel")), "{name}: and the panel colour as its body");
        assert!(near(px(&home, 0, 0), sk.rgb("bg")), "{name}: the background around the key");

        let lit = pixmap(&k[2], name);
        assert!(k[2].lit);
        assert!(near(px(&lit, 6, 50), sk.rgb("pause")), "{name}: the playing slot is lit in its colour");

        let gray = pixmap(&k[7], name);
        assert!(k[7].gray);
        assert!(near(px(&gray, 48, 9), sk.rgb("mute")), "{name}: a played-out slot is gray");
        assert!(!near(px(&gray, 48, 9), sk.rgb("warm")));
    }
}

#[test]
fn blank_keys_are_the_background() {
    let g = demo::game(None);
    let k = faces(&g);
    for name in SKINS {
        let pm = pixmap(&k[layout::MORE_SLOTS], name);
        let bg = skin(name).rgb("bg");
        assert!(pm.pixels().iter().all(|p| near([p.red(), p.green(), p.blue()], bg)), "{name}");
    }
}

#[test]
fn every_key_renders() {
    let g = demo::game(None);
    for name in SKINS {
        for (i, f) in faces(&g).iter().enumerate() {
            let pm = pixmap(f, name);
            assert_eq!((pm.width(), pm.height()), (SIZE, SIZE));
            let colours: std::collections::HashSet<_> = pm.pixels().iter().map(|p| (p.red(), p.green(), p.blue())).collect();
            assert!(f.is_blank() || colours.len() > 3, "{name} key {i} has something on it");
            assert_eq!(image(f, name).dimensions(), (SIZE, SIZE));
        }
    }
}

#[test]
fn write_pngs_when_asked() {
    let Some(dir) = std::env::var_os("RINKDJ_DECK_PNG") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut g = demo::game(None);
    for name in SKINS {
        for (i, f) in faces(&g).iter().enumerate() {
            std::fs::write(dir.join(format!("{name}-{i:02}.png")), png(f, name)).unwrap();
        }
    }
    g.apply(crate::game::Command::Pause).unwrap();
    g.apply(crate::game::Command::ClockToggle).unwrap();
    for name in SKINS {
        for i in [layout::PAUSE, layout::CLOCK, layout::NOW_SLOT] {
            std::fs::write(dir.join(format!("{name}-{i:02}-b.png")), png(&faces(&g)[i], name)).unwrap();
        }
    }
}
