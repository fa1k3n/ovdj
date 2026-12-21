//! Key pictures (SD-04, SD-07): a key face drawn as SVG in a skin's colours and fonts, rasterised with resvg.
//! The skins and the icons are the desktop client's: clients/qt/skins.json and the paths of clients/qt/qml/Icon.qml.
//! A lane's own look (SD-17, SD-19) comes in as `#rrggbb` (drawn as it is, in every skin) and as one of RCP's
//! built-in icon names or SVG path data (drawn as one stroked path, clipped to the icon's box).

use std::collections::HashMap;
use std::fmt::Write;
use std::sync::OnceLock;

pub use resvg::tiny_skia;
use resvg::usvg;

use crate::face::KeyFace;

/// The pixel size of a Stream Deck XL key.
pub const SIZE: u32 = 96;

const SKINS_JSON: &str = include_str!("../../clients/qt/skins.json");
const ANTONIO: &[u8] = include_bytes!("../../clients/qt/fonts/Antonio.ttf");
pub const DEFAULT_SKIN: &str = "lcars";

/// The pictograms, as in clients/qt/qml/Icon.qml: strokes on a 24 × 24 grid.
pub fn icon_path(name: &str) -> Option<&'static str> {
    Some(match name {
        "goal" => "M3 20V9a5 5 0 0 1 5-5h8a5 5 0 0 1 5 5v11M3 20h18M7 8l10 8M17 8L7 16M12 4v16",
        "puck" => "M4 9a8 3 0 1 0 16 0a8 3 0 1 0 -16 0M4 9v5c0 1.7 3.6 3 8 3s8-1.3 8-3V9",
        "box" => "M4.5 13a7.5 7.5 0 1 0 15 0a7.5 7.5 0 1 0 -15 0M12 13V9M10 3h4M12 3v2.5M18 6.5l1.5-1.5",
        "pp" => "M3 7h5M3 7v4h4a2.5 2.5 0 0 1 0 5H3M10 10l2 6 2-6M20 7l-4 7h5M20 7v10",
        "timeout" => "M4 5h16M12 5v14M8 19h8",
        "zamboni" => "M2 16V9h9l2-4h5v11zM18 16h3v-3h-3M4 17.5a2 2 0 1 0 4 0a2 2 0 1 0 -4 0M13 17.5a2 2 0 1 0 4 0a2 2 0 1 0 -4 0",
        "skate" => "M5 3h5v8l7 2a3 3 0 0 1 3 3v1H5zM3 20h18",
        "fade" => "M3 9h4l5-4v14l-5-4H3zM16 9l5 6M21 9l-5 6",
        "whistle" => "M4 14a5 5 0 1 0 10 0a5 5 0 1 0 -10 0M12 10l9-3v4l-7 2",
        "next" => "M5 5l9 7-9 7zM17 5v14",
        "pause" => "M8 5v14M16 5v14",
        "play" => "M7 5l12 7-12 7z",
        "shuffle" => "M3 7h4l10 10h4M3 17h4l3-3M14 10l3-3h4M18 4l3 3-3 3M18 14l3 3-3 3",
        "auto" => "M4 12a8 8 0 0 1 14-5.3M20 3v4.5h-4.5M20 12a8 8 0 0 1-14 5.3M4 21v-4.5h4.5",
        // RCP's built-in lane icons (rcp/src/gametype.rs ICONS) that the set above lacks: the web screen's
        // pictograms (clients/rcp-web/app.js), as one path each (circles as two arcs). `net` is the goal above;
        // `puck`, `pause` and `whistle` are the deck's own.
        "net" => return icon_path("goal"),
        "music" => "M9 18V6l11-2v12M4 18a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0M15 16a2.5 2.5 0 1 0 5 0a2.5 2.5 0 1 0 -5 0",
        "crowd" => {
            "M5.8 8a3.2 3.2 0 1 0 6.4 0a3.2 3.2 0 1 0 -6.4 0M3.5 19c.6-3.2 2.8-5 5.5-5s4.9 1.8 5.5 5M13.9 9a2.6 2.6 0 1 0 5.2 0a2.6 2.6 0 1 0 -5.2 0M16 14c2.4 0 4 1.5 4.5 4.3"
        }
        "mic" => "M9 6a3 3 0 0 1 6 0v5a3 3 0 0 1 -6 0zM5.5 11a6.5 6.5 0 0 0 13 0M12 17.5V21",
        "bolt" => "M13 2L5 14h6l-1 8 8-12h-6l1-8z",
        "burst" => {
            "M8.5 12a3.5 3.5 0 1 0 7 0a3.5 3.5 0 1 0 -7 0M12 2.5v3M12 18.5v3M2.5 12h3M18.5 12h3M5.3 5.3l2.1 2.1M16.6 16.6l2.1 2.1M5.3 18.7l2.1-2.1M16.6 7.4l2.1-2.1"
        }
        "horn" => "M3 10v4h3l9 5V5L6 10H3zM18 9a4 4 0 0 1 0 6M20.5 6.5a8 8 0 0 1 0 11",
        "drum" => "M4 9a8 3 0 1 0 16 0a8 3 0 1 0 -16 0M4 9v7c0 1.7 3.6 3 8 3s8-1.3 8-3V9M6 4l5 4M18 4l-5 4",
        "bell" => "M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15zM10 20.5a2 2 0 0 0 4 0",
        "loop" => "M20 11a8 8 0 0 0-14.3-4.6L4 8M4 4v4h4M4 13a8 8 0 0 0 14.3 4.6L20 16M20 20v-4h-4",
        "trophy" => "M8 4h8v5a4 4 0 0 1-8 0V4zM8 6H5a3 3 0 0 0 3 4M16 6h3a3 3 0 0 1-3 4M12 13v4M8.5 20h7M10 17h4",
        "swap" => "M4 8h14l-3-3M20 16H6l3 3",
        "flag" => "M5 21V4M5 4h11l-2 4 2 4H5",
        "star" => "M12 3l2.7 5.6 6.1.9-4.4 4.3 1 6.1L12 17l-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z",
        "clock" => "M3.5 12a8.5 8.5 0 1 0 17 0a8.5 8.5 0 1 0 -17 0M12 7v5l3.5 2",
        _ => return None,
    })
}

/// What a key's icon draws: a picture by name, else a lane's own path data (only path data: never markup).
fn icon_d(icon: &str) -> Option<&str> {
    icon_path(icon).or_else(|| crate::face::path_data(icon).then_some(icon))
}

/// Ink that reads on a lit key filled with a lane's own colour: dark on a light colour, light on a dark one.
fn ink_on(rgb: [u8; 3]) -> &'static str {
    let lin = |c: u8| {
        let c = c as f64 / 255.0;
        if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) }
    };
    let y = 0.2126 * lin(rgb[0]) + 0.7152 * lin(rgb[1]) + 0.0722 * lin(rgb[2]);
    if y > 0.18 { "#0b0e12" } else { "#fdf6e3" }
}

/// A skin's tokens, from skins.json.
pub struct Skin {
    tokens: HashMap<String, serde_json::Value>,
}

impl Skin {
    /// A colour token as #rrggbb; a lane's own `#rrggbb` is itself; unknown tokens fall back to the accent.
    pub fn color<'a>(&'a self, token: &'a str) -> &'a str {
        if token.len() == 7 && crate::face::color(token).is_some() {
            return token;
        }
        self.tokens.get(token).and_then(|v| v.as_str()).filter(|s| s.starts_with('#')).unwrap_or_else(|| self.color("acc"))
    }
    /// A colour token as RGB.
    pub fn rgb(&self, token: &str) -> [u8; 3] {
        hex(self.color(token))
    }
    fn upper(&self) -> bool {
        self.tokens.get("upper").and_then(|v| v.as_bool()).unwrap_or(false)
    }
    fn tracking(&self) -> f64 {
        self.tokens.get("tracking").and_then(|v| v.as_f64()).unwrap_or(0.0)
    }
    fn lcars(&self) -> bool {
        self.tokens.get("font").and_then(|v| v.as_str()) == Some("Antonio")
    }
}

/// #rrggbb as RGB.
pub fn hex(s: &str) -> [u8; 3] {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).unwrap_or(0);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

fn skins() -> &'static HashMap<String, Skin> {
    static S: OnceLock<HashMap<String, Skin>> = OnceLock::new();
    S.get_or_init(|| {
        let all: HashMap<String, HashMap<String, serde_json::Value>> = serde_json::from_str(SKINS_JSON).expect("skins.json");
        all.into_iter().map(|(k, tokens)| (k, Skin { tokens })).collect()
    })
}

/// A skin by name; unknown names give LCARS.
pub fn skin(name: &str) -> &'static Skin {
    skins().get(name).unwrap_or_else(|| &skins()[DEFAULT_SKIN])
}

/// Antonio from the source tree, and the system's fonts for the Solarized skins (Noto Sans, else DejaVu or Liberation Sans).
fn fonts() -> &'static usvg::FontdbResolver {
    static F: OnceLock<usvg::FontdbResolver> = OnceLock::new();
    F.get_or_init(|| {
        usvg::FontdbResolver::new(|| {
            let mut db = usvg::fontdb::Database::new();
            db.load_font_data(ANTONIO.to_vec());
            db.load_system_fonts();
            db.set_sans_serif_family("Noto Sans");
            db
        })
    })
}

fn tree(svg: &str) -> Result<usvg::Tree, usvg::Error> {
    let resolvers = usvg::Resolvers { font: fonts(), ..usvg::Resolvers::default() };
    usvg::Tree::from_str(svg, &usvg::Options::default(), &resolvers)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn family(sk: &Skin) -> &'static str {
    if sk.lcars() { "Antonio" } else { "Noto Sans, DejaVu Sans, Liberation Sans, sans-serif" }
}

fn text_el(sk: &Skin, s: &str, x: f64, y: f64, size: f64, weight: u32, fill: &str) -> String {
    let spacing = sk.tracking() * size;
    format!(
        r#"<text x="{x}" y="{y}" text-anchor="middle" font-family="{}" font-size="{size:.1}" font-weight="{weight}" letter-spacing="{spacing:.2}" fill="{fill}">{}</text>"#,
        family(sk),
        esc(s)
    )
}

/// How wide a line of text is drawn, in pixels, measured by laying it out.
fn measure(sk: &Skin, s: &str, size: f64, weight: u32) -> f64 {
    let svg =
        format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="1000" height="200">{}</svg>"#, text_el(sk, s, 500.0, 100.0, size, weight, "#000"));
    tree(&svg).ok().and_then(|t| t.root().abs_bounding_box().map(|r| r.width() as f64)).unwrap_or(0.0)
}

/// One line of text, centred at (`x`, `y`), in the skin's case. Too wide for `max` pixels it gets smaller, down to
/// 75 %, and then is cut with ….
#[allow(clippy::too_many_arguments)]
fn text(svg: &mut String, sk: &Skin, s: &str, x: f64, y: f64, size: f64, weight: u32, fill: &str, max: f64) {
    if s.trim().is_empty() {
        return;
    }
    let mut s = if sk.upper() { s.to_uppercase() } else { s.to_string() };
    let mut size = size;
    let w = measure(sk, &s, size, weight);
    if w > max {
        // a little under, as side bearings and rounding don't scale with the size
        size = (size * max / w * 0.97).max(size * 0.75);
        let mut cut: Vec<char> = s.chars().collect();
        while measure(sk, &s, size, weight) > max && cut.len() > 1 {
            cut.pop();
            while cut.last() == Some(&' ') {
                cut.pop();
            }
            s = cut.iter().collect::<String>() + "…";
        }
    }
    svg.push_str(&text_el(sk, &s, x, y, size, weight, fill));
}

/// Words over at most `lines` lines that fit `max` pixels; the last line keeps the rest (and is cut when drawn).
fn wrap(fits: impl Fn(&str) -> bool, s: &str, lines: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for w in s.split_whitespace() {
        let full = out.len() == lines;
        match out.last_mut() {
            Some(l) if full || fits(&format!("{l} {w}")) => {
                l.push(' ');
                l.push_str(w);
            }
            _ => out.push(w.to_string()),
        }
    }
    out
}

/// The SVG of a key face in a skin.
pub fn svg(face: &KeyFace, skin_name: &str) -> String {
    let sk = skin(skin_name);
    let n = SIZE as f64;
    let bg = sk.color("bg");
    let mut s = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{n}" height="{n}" viewBox="0 0 {n} {n}"><rect width="{n}" height="{n}" fill="{bg}"/>"#
    );
    if face.is_blank() {
        s.push_str("</svg>");
        return s;
    }
    let lcars = sk.lcars();
    let color = if face.gray { sk.color("mute") } else { sk.color(if face.color.is_empty() { "acc" } else { &face.color }) };
    let on = if face.color.starts_with('#') { ink_on(hex(color)) } else { sk.color("onAcc") };
    let (body, ink, sub, mark) = if face.lit {
        (color, on, on, on)
    } else if face.gray {
        (sk.color("panel"), sk.color("mute"), sk.color("mute"), sk.color("mute"))
    } else if face.press {
        (sk.color("panel"), sk.color("strong"), sk.color("mute"), color)
    } else {
        // Shows something, presses nothing: no body, the colour in the text.
        (bg, sk.color("strong"), sk.color("mute"), color)
    };
    let r = if lcars { 0 } else { 12 };
    let _ = write!(s, r#"<rect x="2" y="2" width="92" height="92" rx="{r}" fill="{body}"/>"#);
    if face.press && !face.lit {
        // The key's colour as a band along the top: LCARS square and full width, Solarized a rounded bar.
        if lcars {
            let _ = write!(s, r#"<rect x="2" y="2" width="92" height="10" fill="{color}"/>"#);
        } else {
            let _ = write!(s, r#"<rect x="16" y="8" width="64" height="6" rx="3" fill="{color}"/>"#);
        }
    } else if !face.press && !face.lit {
        // A thin rule in the colour under the key's text.
        let _ = write!(s, r#"<rect x="14" y="88" width="68" height="3" rx="1.5" fill="{color}"/>"#);
    }
    if face.hold && !face.gray {
        let _ =
            write!(s, r#"<rect x="5" y="5" width="86" height="86" rx="{r}" fill="none" stroke="{color}" stroke-width="2" stroke-dasharray="6 4"/>"#);
    }
    let (big, label, small) = if lcars { (40.0, 17.0, 13.0) } else { (32.0, 14.0, 11.0) };
    let w = if face.press { 600 } else { 500 };
    if let Some(p) = icon_d(&face.icon) {
        // Clipped to the icon's 24 × 24 box (and its stroke), so a lane's own path cannot draw over the text.
        let _ = write!(
            s,
            r#"<clipPath id="ic"><rect x="-1.5" y="-1.5" width="27" height="27"/></clipPath><g transform="translate(30 17) scale(1.5)"><path d="{}" clip-path="url(#ic)" fill="none" stroke="{mark}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></g>"#,
            esc(p)
        );
        text(&mut s, sk, &face.label, 48.0, 67.0, label, w, ink, 84.0);
        text(&mut s, sk, &face.sub, 48.0, 84.0, small, 400, sub, 84.0);
    } else if !face.big.is_empty() {
        text(&mut s, sk, &face.label, 48.0, 31.0, label, w, if face.press { ink } else { sub }, 84.0);
        let bigcol = if face.lit || face.gray || face.press { ink } else { color };
        text(&mut s, sk, &face.big, 48.0, 66.0, big, 600, bigcol, 84.0);
        text(&mut s, sk, &face.sub, 48.0, 84.0, small, 400, sub, 84.0);
    } else {
        // Text only, such as the title that plays: up to three lines.
        let shown = if sk.upper() { face.label.to_uppercase() } else { face.label.clone() };
        let lines = wrap(|l| measure(sk, l, label, w) <= 84.0, &shown, 3);
        let top = 50.0 - (lines.len() as f64 - 1.0) * label * 0.6;
        for (i, l) in lines.iter().enumerate() {
            text(&mut s, sk, l, 48.0, top + i as f64 * label * 1.2, label, w, ink, 84.0);
        }
        text(&mut s, sk, &face.sub, 48.0, 84.0, small, 400, sub, 84.0);
    }
    s.push_str("</svg>");
    s
}

/// A key face as a pixmap of `SIZE` × `SIZE` (premultiplied RGBA, opaque). Should a lane's own icon or colour
/// ever spoil the picture, the key is drawn without them.
pub fn pixmap(face: &KeyFace, skin_name: &str) -> tiny_skia::Pixmap {
    let tree = tree(&svg(face, skin_name))
        .or_else(|_| tree(&svg(&KeyFace { icon: String::new(), color: String::new(), ..face.clone() }, skin_name)))
        .expect("key svg");
    let mut pm = tiny_skia::Pixmap::new(SIZE, SIZE).expect("pixmap");
    resvg::render(&tree, tiny_skia::Transform::default(), &mut pm.as_mut());
    pm
}

/// A key face as an RGBA image for the device.
pub fn image(face: &KeyFace, skin_name: &str) -> image::RgbaImage {
    let pm = pixmap(face, skin_name);
    image::RgbaImage::from_raw(SIZE, SIZE, pm.data().to_vec()).expect("image size")
}

/// A key face as PNG bytes, for looking at.
pub fn png(face: &KeyFace, skin_name: &str) -> Vec<u8> {
    pixmap(face, skin_name).encode_png().expect("png")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SKINS;

    fn px(pm: &tiny_skia::Pixmap, x: u32, y: u32) -> [u8; 3] {
        let p = pm.pixel(x, y).unwrap().demultiply();
        [p.red(), p.green(), p.blue()]
    }

    fn near(a: [u8; 3], b: [u8; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| x.abs_diff(y) <= 2)
    }

    #[test]
    fn skins_and_icons_load() {
        for name in SKINS {
            assert!(skins().contains_key(name), "{name}");
        }
        assert_eq!(skin("lcars").color("home"), "#b07a62");
        assert_eq!(skin("nope").color("home"), "#b07a62", "unknown skins fall back to LCARS");
        let qml = include_str!("../../clients/qt/qml/Icon.qml");
        for name in ["goal", "puck", "box", "pp", "timeout", "zamboni", "skate", "fade", "whistle", "next", "pause", "play", "shuffle", "auto"] {
            let p = icon_path(name).unwrap();
            assert!(qml.contains(p), "Icon.qml draws {name} the same way");
        }
    }

    /// SD-04, SD-07, SD-10: a key that presses has its colour along the top; a lit one is filled with it; a gray one is gray.
    #[test]
    fn keys_render_in_their_colours() {
        let key =
            KeyFace { label: "Home goal".into(), sub: "Cued".into(), icon: "goal".into(), color: "home".into(), press: true, ..KeyFace::default() };
        for name in SKINS {
            let sk = skin(name);
            let pm = pixmap(&key, name);
            assert!(near(px(&pm, 48, 9), sk.rgb("home")), "{name}: the colour on top");
            assert!(near(px(&pm, 6, 50), sk.rgb("panel")), "{name}: the panel colour as its body");
            assert!(near(px(&pm, 0, 0), sk.rgb("bg")), "{name}: the background around the key");
            let lit = pixmap(&KeyFace { lit: true, color: "pause".into(), ..key.clone() }, name);
            assert!(near(px(&lit, 6, 50), sk.rgb("pause")), "{name}: lit in its colour");
            let gray = pixmap(&KeyFace { gray: true, ..key.clone() }, name);
            assert!(near(px(&gray, 48, 9), sk.rgb("mute")), "{name}: gray");
        }
    }

    /// SD-17: every built-in lane icon of RCP has a picture on the deck, and each is one valid path.
    #[test]
    fn every_rcp_icon_has_a_picture() {
        for name in crate::ICONS {
            let p = icon_path(name).unwrap_or_else(|| panic!("{name} has no picture"));
            assert!(crate::face::path_data(p), "{name}: path data only");
            let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><path d="{p}" stroke="#000" fill="none"/></svg>"##);
            let t = tree(&svg).unwrap();
            let b = t.root().abs_bounding_box().unwrap_or_else(|| panic!("{name} draws nothing"));
            assert!(b.left() >= 0.0 && b.top() >= 0.0 && b.right() <= 24.0 && b.bottom() <= 24.0, "{name} stays in its box: {b:?}");
        }
        assert_eq!(icon_path("net"), icon_path("goal"));
    }

    /// SD-17: a lane's own colour is drawn as it is in every skin: along the top of the key, filling it when lit
    /// (with ink that reads on it), and gray when the lane has nothing.
    #[test]
    fn lane_colours_are_drawn_as_they_are() {
        let key = KeyFace {
            label: "Home goal".into(),
            sub: "Cued".into(),
            icon: "horn".into(),
            color: "#f0a050".into(),
            press: true,
            ..KeyFace::default()
        };
        for name in SKINS {
            let sk = skin(name);
            let pm = pixmap(&key, name);
            assert!(near(px(&pm, 48, 9), [0xf0, 0xa0, 0x50]), "{name}: the lane's colour on top");
            assert!(near(px(&pm, 6, 50), sk.rgb("panel")), "{name}: the body is the skin's");
            let lit = pixmap(&KeyFace { lit: true, ..key.clone() }, name);
            assert!(near(px(&lit, 6, 50), [0xf0, 0xa0, 0x50]), "{name}: lit in the lane's colour");
            let gray = pixmap(&KeyFace { gray: true, ..key.clone() }, name);
            assert!(near(px(&gray, 48, 9), sk.rgb("mute")), "{name}: gray is gray");
        }
        assert_eq!(ink_on([0xf0, 0xc9, 0x4a]), "#0b0e12", "dark ink on yellow");
        assert_eq!(ink_on([0x2a, 0x3a, 0x80]), "#fdf6e3", "light ink on dark blue");
        let s = svg(&KeyFace { lit: true, ..key.clone() }, "solarized-dark");
        assert!(s.contains(r##"fill="#0b0e12""##), "the label reads on the light orange");
    }

    /// SD-19: a lane's own icon is drawn from its path data, clipped to the icon's box; anything that is not path
    /// data is never put in the picture, and the key is drawn without an icon.
    #[test]
    fn lane_path_icons_are_drawn_safely() {
        let mark = skin("lcars").rgb("acc");
        let key = |icon: &str| KeyFace { icon: icon.into(), color: "acc".into(), press: true, ..KeyFace::default() };
        // A square: its left side at icon x 4 is key x 36; its middle (key 48, 35) stays empty.
        let pm = pixmap(&key("M4 4h16v16H4z"), "lcars");
        assert!(near(px(&pm, 36, 35), mark), "the square's side");
        assert!(near(px(&pm, 48, 35), skin("lcars").rgb("panel")), "inside the square");
        // A line far beyond the box is cut at it: drawn at icon (12, 12), not at icon (33, 33) over the label.
        let pm = pixmap(&key("M-100 -100L200 200"), "lcars");
        assert!(near(px(&pm, 48, 35), mark), "in the box");
        assert!(near(px(&pm, 80, 67), skin("lcars").rgb("panel")), "clipped outside the box");
        // Markup, script or a stray quote never get into the SVG.
        for bad in [r#"M4 4"/><script>alert(1)</script><path d="M0 0"#, "<image href='x'/>", "url(#ic)", "M4 4 &amp;"] {
            let s = svg(&key(bad), "lcars");
            assert!(!s.contains("script") && !s.contains("image") && !s.contains("&amp;") && !s.contains("url(#ic)\""), "{bad}: {s}");
            assert!(!s.contains("<path"), "{bad}: no icon at all");
            assert!(tree(&s).is_ok());
        }
        // Odd but allowed path data still gives a picture.
        for odd in ["M", "Mz", "M1e308 1e308L-1e308 0", "M0 0 0 0 0 0 0", "m1,2,3,4,5,6a1 1 0 1 0 2 2", "M 9e 9e 9"] {
            let pm = pixmap(&key(odd), "lcars");
            assert_eq!((pm.width(), pm.height()), (SIZE, SIZE), "{odd}");
        }
    }

    #[test]
    fn blank_keys_are_the_background() {
        for name in SKINS {
            let pm = pixmap(&KeyFace::default(), name);
            let bg = skin(name).rgb("bg");
            assert!(pm.pixels().iter().all(|p| near([p.red(), p.green(), p.blue()], bg)), "{name}");
            assert_eq!(image(&KeyFace::default(), name).dimensions(), (SIZE, SIZE));
        }
    }

    #[test]
    fn text_is_escaped_and_cut() {
        let f = KeyFace { label: "Marlow & Fisk <live> with a very long name indeed".into(), color: "acc".into(), ..KeyFace::default() };
        let s = svg(&f, "solarized-dark");
        assert!(s.contains("&amp;") && s.contains("&lt;live&gt;"));
        assert!(s.contains('…'), "a long title is cut");
        assert!(tree(&s).is_ok());
        for name in SKINS {
            let sk = skin(name);
            let mut out = String::new();
            text(&mut out, sk, "Catch Your Breath and then some more", 48.0, 80.0, 13.0, 400, "#fff", 84.0);
            let t = tree(&format!(r#"<svg xmlns="http://www.w3.org/2000/svg" width="96" height="96">{out}</svg>"#)).unwrap();
            assert!(t.root().abs_bounding_box().unwrap().width() <= 84.5, "{name}: cut to fit the key");
        }
    }

    #[test]
    fn wrap_keeps_words() {
        let short = |l: &str| l.len() <= 10;
        assert_eq!(wrap(short, "Blue Line Blues", 3), vec!["Blue Line", "Blues"]);
        assert_eq!(wrap(|l: &str| l.len() <= 1, "a b c d e f", 2), vec!["a", "b c d e f"]);
    }
}
