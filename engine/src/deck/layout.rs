//! The default Stream Deck XL layout (SD-03, SD-04): what each of the 32 keys shows and does.
//! Pure functions of the game, so the Deck views of the clients and the tests see the same keys as the deck.
//!
//! ```text
//!  0  1  2  3  4  5  6  7    slots 1–8
//!  8  9 10 11 12 13 14 15    Fade out, Pause/Play, Next, Auto | now playing: slot, title, artist, time left
//! 16 17 18 19 20 21 22 23    Home +1, Home −1, score, Away +1, Away −1, clock, period, New game (hold)
//! 24 25 26 27 28 29 30 31    slots 9–16, when there are that many
//! ```

use serde::Serialize;

use crate::game::{Command, Game, Kind};
use crate::model::Team;

pub const COLS: usize = 8;
pub const ROWS: usize = 4;
pub const KEYS: usize = COLS * ROWS;

pub const FADE: usize = 8;
pub const PAUSE: usize = 9;
pub const NEXT: usize = 10;
pub const AUTO: usize = 11;
pub const NOW_SLOT: usize = 12;
pub const NOW_TITLE: usize = 13;
pub const NOW_ARTIST: usize = 14;
pub const NOW_LEFT: usize = 15;
pub const HOME_UP: usize = 16;
pub const HOME_DOWN: usize = 17;
pub const SCORE: usize = 18;
pub const AWAY_UP: usize = 19;
pub const AWAY_DOWN: usize = 20;
pub const CLOCK: usize = 21;
pub const PERIOD: usize = 22;
pub const NEW_GAME: usize = 23;
/// The first key of the bottom row, which has slots 9–16.
pub const MORE_SLOTS: usize = 24;

/// What a key shows. Colours are skin tokens (`home`, `acc`, …), so every client draws it in its own skin.
#[derive(Serialize, Clone, Debug, PartialEq, Eq, Default)]
pub struct KeyFace {
    /// The name on the key.
    pub label: String,
    /// A second, smaller line: the next track of a slot, a hint.
    pub sub: String,
    /// Large text, for numbers: the score, the clock, time left.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub big: String,
    /// An icon name from the clients' icon set.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub icon: String,
    /// The skin token of the key's colour; empty for a blank key.
    pub color: String,
    /// Lit: the slot that plays, a switch that is on.
    pub lit: bool,
    /// Gray: a slot whose tracks have all played, a key with nothing to act on.
    pub gray: bool,
    /// Acts only when held for two seconds.
    pub hold: bool,
    /// Pressing it does something.
    pub press: bool,
}

impl KeyFace {
    #[cfg_attr(not(feature = "deck"), allow(dead_code))]
    pub fn is_blank(&self) -> bool {
        self.label.is_empty() && self.big.is_empty() && self.icon.is_empty()
    }
}

/// What pressing a key does.
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// At once, on press.
    Now(Command),
    /// Only after the key has been held for two seconds (SD-06).
    Hold(Command),
}

/// The slot on a key, if any.
fn slot_ix(g: &Game, key: usize) -> Option<usize> {
    let i = match key {
        0..COLS => key,
        MORE_SLOTS..KEYS => key - MORE_SLOTS + COLS,
        _ => return None,
    };
    (i < g.slots.len()).then_some(i)
}

/// What pressing `key` does, or None for a key that only shows something.
pub fn action(g: &Game, key: usize) -> Option<Action> {
    if let Some(i) = slot_ix(g, key) {
        return Some(Action::Now(Command::PlaySlot { slot: g.slots[i].id.clone() }));
    }
    let score = |team, delta| Some(Action::Now(Command::Score { team, delta }));
    match key {
        FADE => Some(Action::Now(Command::Fade)),
        PAUSE => Some(Action::Now(Command::Pause)),
        NEXT => Some(Action::Now(Command::Next)),
        AUTO => Some(Action::Now(Command::Auto { on: !g.auto })),
        HOME_UP => score(Team::Home, 1),
        HOME_DOWN => score(Team::Home, -1),
        AWAY_UP => score(Team::Away, 1),
        AWAY_DOWN => score(Team::Away, -1),
        CLOCK => Some(Action::Now(Command::ClockToggle)),
        PERIOD => Some(Action::Now(Command::PeriodNext)),
        NEW_GAME => Some(Action::Hold(Command::NewGame)),
        _ => None,
    }
}

/// m:ss, rounded up, so 0:00 is the end.
pub fn mmss(s: f64) -> String {
    let s = s.max(0.0).ceil() as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// A skin token from a slot's colour, `--home` → `home`.
fn token(c: &str) -> String {
    c.trim_start_matches("--").to_string()
}

fn face(label: &str, icon: &str, color: &str) -> KeyFace {
    KeyFace { label: label.into(), icon: icon.into(), color: color.into(), press: true, ..KeyFace::default() }
}

/// The 32 keys, in order: row by row, left to right.
pub fn faces(g: &Game) -> Vec<KeyFace> {
    let mut k = vec![KeyFace::default(); KEYS];
    let now = g.now.as_ref();
    let playing_slot = now.filter(|n| n.kind == Kind::Slot).and_then(|n| n.id.clone());

    for (key, f) in k.iter_mut().enumerate() {
        if let Some(i) = slot_ix(g, key) {
            let s = &g.slots[i];
            let lit = playing_slot.as_deref() == Some(s.id.as_str());
            let next = s.next.and_then(|n| s.tracks.get(n));
            *f = face(&s.name, &s.ic, &token(&s.c));
            f.sub = next.map(|t| t.t.clone()).unwrap_or_else(|| "All played".into());
            f.lit = lit;
            f.gray = next.is_none() && !lit;
        }
    }

    // Transport.
    let idle = now.is_none();
    let paused = now.is_some_and(|n| n.paused);
    k[FADE] = face("Fade out", "fade", "warn");
    k[FADE].lit = now.is_some_and(|n| n.fade > 0.0);
    k[FADE].gray = idle;
    k[PAUSE] = if paused { face("Play", "play", "ok") } else { face("Pause", "pause", "acc") };
    k[PAUSE].lit = paused;
    k[PAUSE].gray = idle;
    k[NEXT] = face("Next", "next", "acc");
    k[AUTO] = face("Auto", "auto", "ok");
    k[AUTO].sub = if g.auto { "On".into() } else { "Off".into() };
    k[AUTO].lit = g.auto;

    // Now playing, over four keys.
    match now.and_then(|n| g.track(n).map(|t| (n, t))) {
        Some((n, t)) => {
            let slot = n.id.as_deref().and_then(|id| g.slots.iter().find(|s| s.id == id));
            let color = slot.map(|s| token(&s.c)).unwrap_or_else(|| "acc".into());
            let info = |label: &str| KeyFace { label: label.into(), color: color.clone(), ..KeyFace::default() };
            k[NOW_SLOT] = KeyFace {
                icon: slot.map(|s| s.ic.clone()).filter(|i| !i.is_empty()).unwrap_or_else(|| "play".into()),
                sub: if n.paused {
                    "Paused".into()
                } else if n.fade > 0.0 {
                    "Fading".into()
                } else {
                    "Now playing".into()
                },
                ..info(slot.map(|s| s.name.as_str()).unwrap_or("Queue"))
            };
            k[NOW_TITLE] = KeyFace { sub: "Title".into(), ..info(&t.t) };
            k[NOW_ARTIST] = KeyFace { sub: "Artist".into(), ..info(&t.a) };
            k[NOW_LEFT] = KeyFace { big: mmss(t.end() - n.pos), sub: "Left".into(), ..info("") };
        }
        None => {
            let info = |label: &str| KeyFace { label: label.into(), color: "mute".into(), gray: true, ..KeyFace::default() };
            k[NOW_SLOT] = KeyFace { icon: "play".into(), sub: "Nothing plays".into(), ..info("Now") };
            k[NOW_LEFT] = KeyFace { big: "–:––".into(), sub: "Left".into(), ..info("") };
        }
    }

    // Score, clock, period.
    let team = |short: &str, big: &str, color: &str| KeyFace { big: big.into(), ..face(short, "", color) };
    k[HOME_UP] = team(&g.teams.home.short, "+1", "home");
    k[HOME_DOWN] = team(&g.teams.home.short, "−1", "home");
    k[HOME_DOWN].gray = g.score.home == 0;
    k[AWAY_UP] = team(&g.teams.away.short, "+1", "away");
    k[AWAY_DOWN] = team(&g.teams.away.short, "−1", "away");
    k[AWAY_DOWN].gray = g.score.away == 0;
    k[SCORE] = KeyFace {
        label: format!("{} · {}", g.teams.home.short, g.teams.away.short),
        big: format!("{}–{}", g.score.home, g.score.away),
        color: "led".into(),
        ..KeyFace::default()
    };
    k[CLOCK] = KeyFace {
        big: mmss(g.clock),
        sub: if g.clock_run { "Running".into() } else { "Stopped".into() },
        lit: g.clock_run,
        ..face("Clock", "", "blue")
    };
    k[PERIOD] =
        KeyFace { big: if g.period > 3 { "OT".into() } else { format!("P{}", g.period) }, sub: "Next ›".into(), ..face("Period", "", "blue") };
    k[NEW_GAME] = KeyFace { sub: "Hold 2 s".into(), hold: true, ..face("New game", "whistle", "danger") };
    k
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::demo;
    use crate::model::Played;

    fn game() -> Game {
        demo::game(None)
    }

    /// SD-03, SD-10: the default layout has the keys the requirement asks for, where they belong.
    #[test]
    fn layout_has_the_default_keys() {
        let g = game();
        let k = faces(&g);
        assert_eq!(k.len(), 32);
        for (i, s) in g.slots.iter().take(8).enumerate() {
            assert_eq!(k[i].label, s.name, "slot {i} in the top row");
        }
        assert_eq!(k[FADE].label, "Fade out");
        assert_eq!(k[PAUSE].label, "Pause");
        assert_eq!(k[NEXT].label, "Next");
        assert_eq!(k[AUTO].label, "Auto");
        assert_eq!((k[HOME_UP].big.as_str(), k[HOME_DOWN].big.as_str()), ("+1", "−1"));
        assert_eq!((k[AWAY_UP].label.as_str(), k[AWAY_DOWN].label.as_str()), ("HAM", "HAM"));
        assert_eq!(k[CLOCK].big, "12:47");
        assert_eq!(k[PERIOD].big, "P2");
        assert_eq!(k[SCORE].big, "2–1");
        assert!(k[NEW_GAME].hold);
        // The demo plays "Blue Line Blues" (120 s) from the pause slot, 40 s in.
        assert_eq!(k[NOW_TITLE].label, "Blue Line Blues");
        assert_eq!(k[NOW_ARTIST].label, "Marlow & Fisk");
        assert_eq!(k[NOW_LEFT].big, "1:20");
        // The demo has 8 slots: the bottom row is blank.
        assert!(k[MORE_SLOTS..].iter().all(KeyFace::is_blank));
    }

    /// SD-03, SD-10: every key that presses maps to a command the game takes, and only those.
    #[test]
    fn every_action_key_maps_to_a_valid_command() {
        let g = game();
        let k = faces(&g);
        for key in 0..KEYS {
            let a = action(&g, key);
            assert_eq!(a.is_some(), k[key].press, "key {key}: press flag and action agree");
            assert_eq!(matches!(a, Some(Action::Hold(_))), k[key].hold, "key {key}: hold flag");
            if let Some(Action::Now(c) | Action::Hold(c)) = a {
                let mut g2 = g.clone();
                assert_eq!(g2.apply(c.clone()), Ok(()), "key {key}: {c:?}");
            }
        }
        assert_eq!(action(&g, 99), None);
    }

    /// SD-04: the slot keys follow the game: icon, name, colour, next track; the playing slot lit, played out gray.
    #[test]
    fn slot_keys_follow_the_game() {
        let mut g = game();
        let k = faces(&g);
        assert_eq!((k[0].icon.as_str(), k[0].color.as_str(), k[0].sub.as_str()), ("goal", "home", "Top Shelf"));
        assert!(k[2].lit, "the pause slot plays in the demo");
        assert!(!k[0].lit);
        assert!(k[7].gray, "warm-up has played out");
        assert_eq!(k[7].sub, "All played");

        g.apply(Command::PlaySlot { slot: "pen".into() }).unwrap();
        let k = faces(&g);
        assert!(k[3].lit && !k[2].lit);
        assert_eq!(k[NOW_TITLE].label, g.track(g.now.as_ref().unwrap()).unwrap().t);
        assert_eq!(k[NOW_SLOT].label, "Penalty");

        for t in &mut g.slots[1].tracks {
            t.st = Played::X;
        }
        g.slots[1].next = None;
        assert!(faces(&g)[1].gray);

        g.apply(Command::NewGame).unwrap();
        assert!(!faces(&g)[7].gray, "a new game makes every slot waiting again");
    }

    #[test]
    fn transport_keys_follow_the_game() {
        let mut g = game();
        g.apply(Command::Pause).unwrap();
        let k = faces(&g);
        assert_eq!((k[PAUSE].label.as_str(), k[PAUSE].icon.as_str()), ("Play", "play"));
        assert!(k[PAUSE].lit);
        g.apply(Command::Panic).unwrap();
        let k = faces(&g);
        assert!(k[FADE].gray && k[PAUSE].gray);
        assert_eq!(k[NOW_LEFT].big, "–:––");
        assert_eq!(action(&g, AUTO), Some(Action::Now(Command::Auto { on: false })));
        g.apply(Command::Auto { on: false }).unwrap();
        assert!(!faces(&g)[AUTO].lit);
        assert_eq!(action(&g, AUTO), Some(Action::Now(Command::Auto { on: true })));
    }

    #[test]
    fn more_than_eight_slots_go_on_the_bottom_row() {
        let mut g = game();
        let mut extra = g.slots[1].clone();
        extra.id = "x".into();
        extra.name = "Extra".into();
        g.slots.push(extra);
        assert_eq!(faces(&g)[MORE_SLOTS].label, "Extra");
        assert_eq!(action(&g, MORE_SLOTS), Some(Action::Now(Command::PlaySlot { slot: "x".into() })));
        assert_eq!(action(&g, MORE_SLOTS + 1), None);
    }

    #[test]
    fn mmss_rounds_up() {
        assert_eq!(mmss(80.0), "1:20");
        assert_eq!(mmss(79.2), "1:20");
        assert_eq!(mmss(0.0), "0:00");
        assert_eq!(mmss(-3.0), "0:00");
        assert_eq!(mmss(1200.0), "20:00");
    }
}
