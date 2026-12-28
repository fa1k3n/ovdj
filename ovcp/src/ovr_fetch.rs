//! The OVR edge (feature `ovr`): reads the followed game's pages from stats.swehockey.se and hands them to the
//! hub. Never OVR's own server: only the public pages.
//!
//! The events page every 10 seconds. The site caches it for 15 s (`cache-control: public,max-age=15`), and in a
//! test on 2026-12-20 a change showed up about 10 s (1–21 s) after its "Last update"; asking faster gains
//! nothing and only loads the site. The cache is not bypassed. The line-up once, then every 3 minutes until the
//! game starts (it is often filled in late).
//!
//! Players' names are children's names: they stay in the hub's memory. The log here has counts, event types,
//! times and the game's id, never names.

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use tokio::time::MissedTickBehavior;

use crate::door::{Follows, Out};
use crate::handle::Shared;
use crate::line::{Command, MatchOp};
use crate::ovr::{self, Change};

pub const BASE: &str = "https://stats.swehockey.se";
pub const POLL: Duration = Duration::from_secs(10);
pub const LINEUP_EVERY: Duration = Duration::from_secs(180);
/// A finished game is read once a minute, in case of late corrections.
const FINAL_EVERY: u32 = 6;
/// A plain name, nothing about the person running it.
const AGENT: &str = "OVDJ/0.1";

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| reqwest::Client::builder().user_agent(AGENT).timeout(Duration::from_secs(8)).build().expect("an HTTP client"))
}

/// `MATCH GAMES` waits on the site before it runs, from here on.
pub fn attach(s: &Shared) {
    let shared = s.clone();
    s.set_lookup(Arc::new(move |l| {
        let (s, l) = (looks_up(l).then(|| shared.clone())?, l.to_string());
        Some(Box::pin(async move { before_line(&s, &l).await }))
    }));
}

/// Whether a line waits on the site before it runs (`MATCH GAMES`): the server runs it beside the others.
fn looks_up(line: &str) -> bool {
    matches!(crate::line::parse(line).cmd, Ok(Command::Match(MatchOp::Games(_))))
}

/// Where the pages are read from: the site, or a test's server.
fn base() -> &'static str {
    BASE_URL.get().map_or(BASE, String::as_str)
}
static BASE_URL: OnceLock<String> = OnceLock::new();

/// Read the pages from another address (the tests); once, before anything is read.
pub fn use_base(url: &str) {
    let _ = BASE_URL.set(url.to_string());
}

/// Before a line runs: for `MATCH GAMES`, the day's list is read from the site unless it was read in the last
/// minute ([`crate::game::GAMES_FOR_MS`]). A failed read is logged, and the command answers 500.
async fn before_line(s: &Shared, line: &str) {
    let Ok(Command::Match(MatchOp::Games(date))) = crate::line::parse(line).cmd else { return };
    let local = chrono::Local::now();
    let (today, time) = (local.format("%Y-%m-%d").to_string(), local.format("%H:%M").to_string());
    let date = date.unwrap_or_else(|| today.clone());
    let mut wanted = None;
    s.act(|hub, now| {
        wanted = hub.games_wanted(&date, &today, now);
        Out::default()
    })
    .await;
    let Some(district) = wanted else { return };
    let r = get(client(), &format!("/GamesByDate/{date}/ByTime/{district}"))
        .await
        .and_then(|b| ovr::parse_games(&b).ok_or_else(|| "not a games page".to_string()));
    match r {
        Ok(games) => {
            eprintln!("ovr: games on {date}: {}", games.len());
            s.act(|hub, now| {
                hub.games(&date, &games, &today, &time, now);
                Out::default()
            })
            .await;
        }
        Err(e) => eprintln!("ovr: games on {date}: {e}"),
    }
}

/// Runs for ever: follows whatever game the hub has chosen (`MATCH GAME`) while OVR feeds the game
/// time or the match data; the screens get the changes. Else nothing is read. The line-up is match data.
pub async fn run(s: Shared) {
    let client = client();
    let mut every = tokio::time::interval(POLL);
    every.set_missed_tick_behavior(MissedTickBehavior::Delay);
    // The game followed and the hub's count of game changes: a change starts afresh (no page, no line-up).
    let mut following = (String::new(), 0);
    let mut last: Option<ovr::Page> = None;
    let mut roster: Option<(bool, Instant)> = None; // (read, when last tried)
    let mut tick = 0u32;
    loop {
        every.tick().await;
        tick += 1;
        let mut now = Follows::default();
        s.act(|hub, _| {
            now = hub.follows();
            Out::default()
        })
        .await;
        let Some(game) = now.game else { continue };
        if (&game, now.switches) != (&following.0, following.1) {
            following = (game.clone(), now.switches);
            last = None;
            roster = None;
        }
        let started = last.as_ref().is_some_and(|p| !p.events.is_empty());
        if last.as_ref().is_some_and(|p| p.final_) && !tick.is_multiple_of(FINAL_EVERY) {
            continue;
        }

        let due = match roster {
            None => true,
            Some((read, at)) => (!read || !started) && at.elapsed() >= LINEUP_EVERY,
        };
        if due && now.lineup {
            let r = get(client, &format!("/Game/LineUps/{game}"))
                .await
                .and_then(|b| ovr::parse_lineup(&b).ok_or_else(|| "not a line-up page".to_string()));
            match r {
                Ok(r) => {
                    let players: usize = r.teams.iter().map(|t| t.players.len()).sum();
                    eprintln!("ovr: game {game}: line-up, {} teams, {players} players", r.teams.len());
                    s.act(|hub, _| {
                        hub.ovr_roster(&game, r);
                        Out::default()
                    })
                    .await;
                    roster = Some((true, Instant::now()));
                }
                Err(e) => {
                    eprintln!("ovr: game {game}: line-up: {e}");
                    roster = Some((roster.is_some_and(|r| r.0), Instant::now()));
                }
            }
        }

        let t0 = Instant::now();
        let r =
            get(client, &format!("/Game/Events/{game}")).await.and_then(|b| ovr::parse_events(&b).ok_or_else(|| "not an events page".to_string()));
        match r {
            Ok(page) => {
                if last.as_ref().is_none_or(|l| l.updated != page.updated) {
                    eprintln!("ovr: game {game}: {} ({} ms)", summary(last.as_ref(), &page), t0.elapsed().as_millis());
                }
                last = Some(page.clone());
                s.act(|hub, _| hub.ovr_page(&game, page)).await;
            }
            Err(e) => {
                eprintln!("ovr: game {game}: {e}");
                s.act(|hub, _| hub.ovr_failed(&game)).await;
            }
        }
    }
}

async fn get(client: &reqwest::Client, path: &str) -> Result<String, String> {
    let r = client.get(format!("{}{path}", base())).send().await.map_err(|e| e.without_url().to_string())?;
    if !r.status().is_success() {
        return Err(format!("HTTP {}", r.status()));
    }
    r.text().await.map_err(|e| e.without_url().to_string())
}

/// For the log: counts and types, no names.
fn summary(before: Option<&ovr::Page>, page: &ovr::Page) -> String {
    let (mut new, mut fixed, mut gone) = (Vec::new(), Vec::new(), Vec::new());
    for c in ovr::diff(before.map_or(&[][..], |p| &p.events[..]), &page.events) {
        match c {
            Change::New(e) => new.push(format!("{} {} {}", e.clock, e.kind.name(), e.team)),
            Change::Corrected(e) => fixed.push(format!("{} {} {}", e.clock, e.kind.name(), e.team)),
            Change::Removed(e) => gone.push(format!("{} {} {}", e.clock, e.kind.name(), e.team)),
        }
    }
    let score = page.score.map_or("-".into(), |(h, a)| format!("{h}-{a}"));
    format!(
        "updated {}, {} events, score {score}, period {}, clock {}{}; new [{}], corrected [{}], removed [{}]",
        page.updated.as_deref().unwrap_or("?"),
        page.events.len(),
        page.period.map_or("-".into(), |p| p.to_string()),
        page.clock.as_deref().unwrap_or("-"),
        if page.final_ { ", final" } else { "" },
        new.join(", "),
        fixed.join(", "),
        gone.join(", ")
    )
}
