//! A made-up demo library, and generated audio for its local tracks, so the engine has something to play.

use std::f64::consts::TAU;
use std::fs;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use crate::game::{Game, Kind, Now};
use crate::model::{Mode, Played, Slot, Source, Team, Track};

fn t(t: &str, a: &str, src: Source, dur: f64, start: f64, len: f64, played: bool) -> Track {
    Track { t: t.into(), a: a.into(), src, path: None, dur, start, len, st: if played { Played::X } else { Played::W } }
}
use Source::{Local as L, Spotify as S, Stream as N};

#[allow(clippy::too_many_arguments)]
fn slot(id: &str, name: &str, c: &str, mode: Mode, keys: &str, ic: &str, next: Option<usize>, tracks: Vec<Track>) -> Slot {
    Slot {
        id: id.into(),
        name: name.into(),
        c: c.into(),
        mode,
        keys: keys.into(),
        ic: ic.into(),
        team: None,
        interrupt: false,
        continuous: false,
        next,
        tracks,
    }
}

/// The demo game, mid second period. With `dir`, local tracks point at generated files there.
pub fn game(dir: Option<&Path>) -> Game {
    let mut home = slot(
        "home",
        "Home goal",
        "--home",
        Mode::Sequence,
        "F1 · K1",
        "goal",
        Some(2),
        vec![
            t("Goal Horn Anthem", "The Ice Kings", L, 60.0, 12.5, 20.0, true),
            t("Light the Lamp", "Norrby Brass", L, 55.0, 6.0, 18.0, true),
            t("Top Shelf", "Pale Harbour", S, 201.0, 58.2, 22.0, false),
        ],
    );
    home.team = Some(Team::Home);
    home.interrupt = true;
    let mut away = slot(
        "away",
        "Away goal",
        "--away",
        Mode::Random,
        "F2 · K2",
        "goal",
        Some(1),
        vec![t("Polite Applause", "Sundby Brass", L, 40.0, 3.0, 15.0, true), t("Quiet Clap", "Marlow & Fisk", L, 45.0, 4.0, 15.0, false)],
    );
    away.team = Some(Team::Away);
    away.interrupt = true;
    let pause = slot(
        "pause",
        "Pause music",
        "--pause",
        Mode::Shuffle,
        "F3 · K3",
        "puck",
        Some(5),
        vec![
            t("Faceoff Fever", "Sundby Brass", L, 90.0, 0.0, 0.0, true),
            t("Crosscheck", "Iron Valley", L, 100.0, 5.0, 0.0, true),
            t("Icebreaker", "Lena Brask", S, 190.0, 12.0, 0.0, true),
            t("Neutral Zone", "Pale Harbour", S, 204.0, 0.0, 0.0, true),
            t("Blue Line Blues", "Marlow & Fisk", L, 120.0, 0.0, 0.0, false),
            t("Northern Engine", "The Ice Kings", L, 110.0, 12.0, 0.0, false),
            t("Zamboni Dreams", "Pale Harbour", S, 242.0, 31.0, 0.0, false),
            t("Overtime Heart", "Lena Brask", N, 228.0, 44.0, 0.0, false),
            t("Slapshot Swing", "Norrby Brass", L, 95.0, 0.0, 0.0, false),
            t("Glass Rattle", "Iron Valley", L, 100.0, 8.0, 0.0, false),
            t("Bench Clearer", "The Ice Kings", S, 188.0, 0.0, 0.0, false),
            t("Odd-Man Rush", "Sundby Brass", L, 90.0, 4.0, 0.0, false),
        ],
    );
    let pen = slot(
        "pen",
        "Penalty",
        "--pen",
        Mode::Random,
        "F4 · K6",
        "box",
        Some(1),
        vec![
            t("Two Minutes", "Iron Valley", L, 60.0, 10.0, 25.0, true),
            t("Sin Bin Shuffle", "Norrby Brass", L, 60.0, 15.0, 25.0, false),
            t("Hooking Blues", "Marlow & Fisk", S, 210.0, 40.0, 25.0, false),
            t("Boarding Pass", "Pale Harbour", S, 188.0, 22.0, 25.0, false),
            t("Delay of Game", "Lena Brask", L, 60.0, 9.0, 25.0, false),
        ],
    );
    let pp = slot(
        "pp",
        "Power play",
        "--warn",
        Mode::Sequence,
        "F5 · K7",
        "pp",
        Some(0),
        vec![
            t("Full Strength", "The Ice Kings", L, 70.0, 10.0, 30.0, false),
            t("Man Up", "Iron Valley", S, 199.0, 12.0, 30.0, false),
            t("Five on Four", "Sundby Brass", L, 60.0, 0.0, 30.0, false),
            t("Extra Skater", "Pale Harbour", S, 211.0, 48.0, 30.0, false),
        ],
    );
    let to = slot(
        "to",
        "Timeout",
        "--blue",
        Mode::Random,
        "F6 · K8",
        "timeout",
        Some(1),
        vec![
            t("Breather", "Lena Brask", L, 50.0, 0.0, 30.0, true),
            t("Catch Your Breath", "Marlow & Fisk", S, 203.0, 35.0, 30.0, false),
            t("Thirty Seconds", "Norrby Brass", L, 45.0, 0.0, 30.0, false),
            t("Huddle", "Iron Valley", L, 60.0, 14.0, 30.0, false),
            t("Clipboard", "Pale Harbour", S, 176.0, 20.0, 30.0, false),
            t("Regroup", "The Ice Kings", L, 60.0, 6.0, 30.0, false),
        ],
    );
    let mut int = slot(
        "int",
        "Intermission",
        "--ok",
        Mode::Playlist,
        "F7 · K11",
        "zamboni",
        Some(0),
        vec![
            t("Long Break Mix", "Various", N, 612.0, 0.0, 0.0, false),
            t("Ice Resurface", "Pale Harbour", S, 233.0, 0.0, 0.0, false),
            t("Hot Dog Line", "Sundby Brass", L, 100.0, 0.0, 0.0, false),
            t("Chuck-a-Puck", "Norrby Brass", L, 90.0, 0.0, 0.0, false),
            t("Kiss Cam", "Lena Brask", S, 214.0, 0.0, 0.0, false),
            t("Fifty-Fifty Draw", "Iron Valley", L, 95.0, 0.0, 0.0, false),
        ],
    );
    int.continuous = true;
    let mut warm = slot(
        "warm",
        "Warm-up",
        "--warm",
        Mode::Playlist,
        "F8 · K12",
        "skate",
        None,
        vec![
            t("Skate Out", "The Ice Kings", L, 90.0, 0.0, 0.0, true),
            t("Line Rush", "Iron Valley", L, 90.0, 0.0, 0.0, true),
            t("Pucks Out", "Pale Harbour", S, 205.0, 0.0, 0.0, true),
            t("Stretch", "Lena Brask", L, 80.0, 0.0, 0.0, true),
        ],
    );
    warm.continuous = true;
    let queue = vec![
        t("Rink Rat Rock", "Iron Valley", L, 90.0, 0.0, 0.0, true),
        t("Twig and Twine", "Lena Brask", S, 196.0, 6.0, 0.0, true),
        t("Mezzanine Lights", "Pale Harbour", S, 224.0, 12.0, 0.0, false),
        t("Last Shift", "The Ice Kings", L, 100.0, 0.0, 0.0, false),
        t("Sweater Weather Waltz", "Sundby Brass", N, 205.0, 20.0, 0.0, false),
        t("Backcheck Boogie", "Norrby Brass", L, 85.0, 4.0, 0.0, false),
    ];
    let mut g = Game::new(vec![home, away, pause, pen, pp, to, int, warm], queue);
    g.teams = crate::game::Teams {
        home: crate::game::TeamInfo { name: "Norrby Lynx".into(), short: "NOR".into() },
        away: crate::game::TeamInfo { name: "Hammarvik Ravens".into(), short: "HAM".into() },
    };
    g.session = Some("Demo".into());
    g.score.home = 2;
    g.score.away = 1;
    g.period = 2;
    g.clock = 767.0;
    if let Some(dir) = dir {
        let all = g.slots.iter_mut().flat_map(|s| s.tracks.iter_mut()).chain(g.queue.iter_mut());
        for tr in all {
            tr.path = Some(match tr.src {
                Source::Local => dir.join(file_name(&tr.t)).to_string_lossy().into_owned(),
                Source::Spotify => format!("spotify:track:demo-{}", slug(&tr.t)),
                Source::Stream => format!("https://radio.example.org/{}", slug(&tr.t)),
            });
        }
    }
    g.now = Some(Now { kind: Kind::Slot, id: Some("pause".into()), i: 4, pos: 40.0, paused: false, fade: 0.0, preview: false, cued: false });
    g
}

fn slug(t: &str) -> String {
    t.chars()
        .filter_map(|c| {
            if c.is_ascii_alphanumeric() {
                Some(c.to_ascii_lowercase())
            } else if c == ' ' {
                Some('-')
            } else {
                None
            }
        })
        .collect()
}
fn file_name(t: &str) -> String {
    format!("{}.wav", slug(t))
}

/// Write the audio of every local demo track into `dir`, unless it is there already.
pub fn generate(game: &Game, dir: &Path) -> anyhow::Result<usize> {
    fs::create_dir_all(dir)?;
    let mut made = 0;
    let all = game.slots.iter().flat_map(|s| s.tracks.iter().map(move |t| (s.id.as_str(), t))).chain(game.queue.iter().map(|t| ("queue", t)));
    for (slot, tr) in all.filter(|(_, t)| t.src == Source::Local) {
        let path = dir.join(file_name(&tr.t));
        if !path.exists() {
            write_wav(&path, &synth(&tr.t, tr.dur, slot == "home" || slot == "away"))?;
            made += 1;
        }
    }
    Ok(made)
}

const RATE: u32 = 22050;

/// A little tune from the title: a chord progression played as an arpeggio over a kick drum;
/// goal songs start with a horn. Not music, but each track sounds different and you can hear where it is.
fn synth(title: &str, dur: f64, goal: bool) -> Vec<i16> {
    let mut h: u64 = 1469598103934665603;
    for b in title.bytes() {
        h = (h ^ b as u64).wrapping_mul(1099511628211);
    }
    let bpm = 96.0 + (h % 48) as f64;
    let root = 110.0 * 2f64.powf((h >> 8) as f64 % 12.0 / 12.0);
    let beat = 60.0 / bpm;
    let prog = [[0, 4, 7], [7, 11, 14], [9, 12, 16], [5, 9, 12]]; // I V vi IV
    let n = (dur * RATE as f64) as usize;
    let mut out = Vec::with_capacity(n);
    for k in 0..n {
        let s = k as f64 / RATE as f64;
        let b = s / beat;
        let bar = (b / 4.0) as usize;
        let chord = prog[bar % 4];
        // arpeggio: eighth notes walking the chord, an octave up on odd bars
        let e = (b * 2.0) as usize;
        let note = chord[e % 3] + if bar % 2 == 1 { 12 } else { 0 };
        let f = root * 2f64.powf(note as f64 / 12.0) * 2.0;
        let te = (b * 2.0).fract() * beat / 2.0;
        let pluck = (TAU * f * s).sin() * (-te * 6.0).exp() * 0.22 + (TAU * f * 2.0 * s).sin() * (-te * 9.0).exp() * 0.06;
        // bass on the beat
        let tb = b.fract() * beat;
        let bass = (TAU * root * 2f64.powf(chord[0] as f64 / 12.0) / 2.0 * s).sin() * (-tb * 3.0).exp() * 0.18;
        // kick: a falling sine on each beat
        let kick = (TAU * (50.0 + 90.0 * (-tb * 30.0).exp()) * tb).sin() * (-tb * 12.0).exp() * 0.35;
        // a horn for the first 2.5 s of goal songs
        let horn = if goal && s < 2.5 { ((TAU * 155.0 * s).sin().signum() * 0.12 + (TAU * 233.0 * s).sin() * 0.1) * (1.0 - s / 2.5) } else { 0.0 };
        // fade in and out over a second
        let env = (s.min(dur - s) / 1.0).clamp(0.0, 1.0);
        out.push(((pluck + bass + kick + horn) * env * 0.9 * 32767.0).clamp(-32767.0, 32767.0) as i16);
    }
    out
}

fn write_wav(path: &PathBuf, samples: &[i16]) -> anyhow::Result<()> {
    let mut w = BufWriter::new(fs::File::create(path)?);
    let data = (samples.len() * 2) as u32;
    w.write_all(b"RIFF")?;
    w.write_all(&(36 + data).to_le_bytes())?;
    w.write_all(b"WAVEfmt ")?;
    w.write_all(&16u32.to_le_bytes())?;
    w.write_all(&1u16.to_le_bytes())?; // PCM
    w.write_all(&1u16.to_le_bytes())?; // mono
    w.write_all(&RATE.to_le_bytes())?;
    w.write_all(&(RATE * 2).to_le_bytes())?;
    w.write_all(&2u16.to_le_bytes())?;
    w.write_all(&16u16.to_le_bytes())?;
    w.write_all(b"data")?;
    w.write_all(&data.to_le_bytes())?;
    for s in samples {
        w.write_all(&s.to_le_bytes())?;
    }
    w.flush()?;
    Ok(())
}
