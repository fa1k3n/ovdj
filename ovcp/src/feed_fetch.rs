//! The game feed's edge (feature `ovr`, #467): reads the followed game from its site and hands it to the hub. Only what the sites show
//! everybody, without a login, and nothing is sent to them.
//!
//! - **OVR**, stats.swehockey.se: the events page every 10 seconds. The site caches it for 15 s (`cache-control:
//!   public,max-age=15`), and in a test on 2026-12-20 a change showed up about 10 s (1–21 s) after its "Last update"; asking faster
//!   gains nothing and only loads the site. The cache is not bypassed. The line-up once, then every 3 minutes until the game starts
//!   (it is often filled in late).
//! - **Profixio**: the match page once, for the signed address of its JSON, and again when that is no longer good. The JSON every 10
//!   seconds, and at once when the site's push connection says that something happened.
//! - **Genius Sports**: the game's JSON every 10 seconds, asked for only if it is another than last time. There is none before the game's
//!   table has begun: until then the teams and the start come from the league's list.
//!
//! Players' names are often children's names: they stay in the hub's memory. The log here has counts, event types,
//! times and the game's id, never names.

use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use futures_util::{SinkExt, StreamExt};
use tokio::sync::Notify;
use tokio::time::MissedTickBehavior;
use tokio_tungstenite::tungstenite::Message;

use crate::door::{Follows, Out};
use crate::feed::{self, Change, Listed, Page, Roster};
use crate::feed::{Genius, Profixio};
use crate::handle::Shared;
use crate::line::{Command, MatchOp};
use crate::words::Source;
use crate::{genius, ovr, profixio};

pub const POLL: Duration = Duration::from_secs(10);
pub const LINEUP_EVERY: Duration = Duration::from_secs(180);
/// A finished game is read once a minute, in case of late corrections.
const FINAL_EVERY: Duration = Duration::from_secs(60);
/// Two pushes close together are one reading.
const APART: Duration = Duration::from_secs(1);
/// How old a league's list may be when only the teams and the start are taken from it: it is large.
const LIST_FOR: Duration = Duration::from_secs(600);
/// A plain name, nothing about the person running it.
const AGENT: &str = "OVDJ/0.1";

/// Which games the lists show, from `default.toml`.
#[derive(Clone, Debug, Default)]
pub struct Lists {
    /// OVR's district, its number on the site.
    pub district: u32,
    pub profixio: Profixio,
    pub genius: Genius,
}

fn client() -> &'static reqwest::Client {
    static CLIENT: OnceLock<reqwest::Client> = OnceLock::new();
    CLIENT.get_or_init(|| reqwest::Client::builder().user_agent(AGENT).timeout(Duration::from_secs(8)).build().expect("an HTTP client"))
}

/// `MATCH GAMES` waits on the site before it runs, from here on.
pub fn attach(s: &Shared, lists: Lists) {
    let (shared, lists) = (s.clone(), Arc::new(lists));
    s.set_lookup(Arc::new(move |l| {
        let (s, l, lists) = (looks_up(l).then(|| shared.clone())?, l.to_string(), lists.clone());
        Some(Box::pin(async move { before_line(&s, &l, &lists).await }))
    }));
}

/// Whether a line waits on the site before it runs (`MATCH GAMES`): the server runs it beside the others.
fn looks_up(line: &str) -> bool {
    matches!(crate::line::parse(line).cmd, Ok(Command::Match(MatchOp::Games(_))))
}

/// The sites' addresses, or a test's server for all of them.
fn at(site: &'static str) -> &'static str {
    BASE_URL.get().map_or(site, String::as_str)
}
static BASE_URL: OnceLock<String> = OnceLock::new();
const OVR: &str = "https://stats.swehockey.se";
const PROFIXIO: &str = "https://www.profixio.com";
/// A game's JSON, and the leagues' lists.
const GENIUS: &str = "https://fibalivestats.dcd.shared.geniussports.com";
const GENIUS_LISTS: &str = "https://hosted.dcd.shared.geniussports.com";

/// Read the pages from another address (the tests); once, before anything is read.
pub fn use_base(url: &str) {
    let _ = BASE_URL.set(url.to_string());
}

/// Before a line runs: for `MATCH GAMES`, the day's list is read from the site unless it was read in the last
/// minute ([`crate::game::GAMES_FOR_MS`]). A failed read is logged, and the command answers 500.
async fn before_line(s: &Shared, line: &str, lists: &Lists) {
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
    let Some(site) = wanted else { return };
    match games(site, &date, lists).await {
        Ok(games) => {
            eprintln!("{}: games on {date}: {}", site.word(), games.len());
            s.act(|hub, now| {
                hub.games(site, &date, &games, &today, &time, now);
                Out::default()
            })
            .await;
        }
        Err(e) => eprintln!("{}: games on {date}: {e}", site.word()),
    }
}

async fn games(site: Source, date: &str, lists: &Lists) -> Result<Vec<Listed>, String> {
    const NOT: &str = "not a games page";
    match site {
        Source::Ovr => {
            let page = get(&format!("{}/GamesByDate/{date}/ByTime/{}", at(OVR), lists.district)).await?;
            ovr::parse_games(&page).ok_or_else(|| NOT.into())
        }
        Source::Profixio => {
            let p = &lists.profixio;
            let mut url = format!("{}/app/lx/{}?t=matches&from={date}&to={date}", at(PROFIXIO), p.organisation);
            for (k, v) in [("club", p.club), ("venue", p.venue)] {
                if let Some(v) = v {
                    url += &format!("&{k}={v}");
                }
            }
            profixio::parse_games(&get(&url).await?).ok_or_else(|| NOT.into())
        }
        Source::Genius => {
            let mut all: Vec<Listed> = schedules(&lists.genius).await?.0.into_iter().filter(|(d, _)| d == date).map(|(_, g)| g).collect();
            all.sort_by(|a, b| a.time.cmp(&b.time));
            Ok(all)
        }
    }
}

/// The leagues' lists, every game with its day, and whether a league is missing; read side by side, since the asking screen waits.
/// A league that cannot be read takes nothing from the others (#614): it is an error only when none can.
async fn schedules(c: &Genius) -> Result<(Vec<(String, Listed)>, bool), String> {
    let read = c.competitions.iter().map(|id| async move {
        let page = get(&format!("{}/SBF/en/competition/{id}/schedule", at(GENIUS_LISTS))).await?;
        genius::parse_schedule(&page).ok_or_else(|| "not a games page".to_string())
    });
    let (mut all, mut failed) = (Vec::new(), Vec::new());
    for (id, r) in c.competitions.iter().zip(futures_util::future::join_all(read).await) {
        match r {
            Ok(games) => all.extend(games),
            Err(e) => failed.push(format!("league {id}: {e}")),
        }
    }
    if !failed.is_empty() {
        let failures = failed.join("; ");
        if failed.len() == c.competitions.len() {
            return Err(failures);
        }
        eprintln!("genius: {failures}");
    }
    Ok((all, !failed.is_empty()))
}

/// What was read of a game: its state, and its line-up where that comes with it.
type Read = (Page, Option<Roster>);

/// The game followed on its site, with what is kept between two readings.
struct Reader {
    game: String,
    /// The line-up on OVR, which is a page of its own: whether it was read, and when it was last tried.
    roster: Option<(bool, Instant)>,
    /// Profixio's match page, and the task that listens for its pushes.
    page: Option<profixio::Match>,
    pushes: Option<tokio::task::JoinHandle<()>>,
    /// Genius Sports' mark of the JSON last read, and what it said.
    tag: Option<(String, Read)>,
    /// Whether Genius Sports' JSON of the game has been read, now or before a restart: its table has begun.
    begun: bool,
    /// The game in the league's list, and when that was read.
    listed: Option<(Option<Page>, Instant)>,
}

impl Drop for Reader {
    fn drop(&mut self) {
        if let Some(p) = &self.pushes {
            p.abort();
        }
    }
}

impl Reader {
    fn new(game: &str) -> Reader {
        Reader { game: game.into(), roster: None, page: None, pushes: None, tag: None, begun: false, listed: None }
    }

    async fn read(&mut self, site: Source, lists: &Lists, pushed: &Arc<Notify>) -> Result<Read, String> {
        match site {
            Source::Ovr => {
                let page = get(&format!("{}/Game/Events/{}", at(OVR), self.game)).await?;
                Ok((ovr::parse_events(&page).ok_or("not an events page")?, None))
            }
            Source::Profixio => self.profixio(pushed).await,
            Source::Genius => self.genius(lists).await,
        }
    }

    async fn profixio(&mut self, pushed: &Arc<Notify>) -> Result<Read, String> {
        // the signed address is good for some hours: when it is refused the page is read again, once
        for again in [false, true] {
            if self.page.is_none() || again {
                let html = get(&format!("{}/app/lx/match/{}", at(PROFIXIO), self.game)).await?;
                let m = profixio::parse_match(&html).ok_or("not a match page")?;
                // the page names an address: only the site's own is asked
                if !m.resync.starts_with(&format!("{}/", at(PROFIXIO))) {
                    return Err("the match page names another address".into());
                }
                if let Some(key) = m.key.clone().filter(|_| self.pushes.is_none() && BASE_URL.get().is_none()) {
                    self.pushes = Some(tokio::spawn(listen(key, self.game.clone(), pushed.clone())));
                }
                self.page = Some(m);
            }
            let m = self.page.as_ref().expect("read above");
            let r = client().get(&m.resync).header("Accept", "application/json").send().await.map_err(|e| e.without_url().to_string())?;
            if [401, 403, 410].contains(&r.status().as_u16()) && !again {
                continue;
            }
            if !r.status().is_success() {
                return Err(format!("HTTP {}", r.status()));
            }
            // the clock is counted from the site's own time
            let date = r.headers().get("date").and_then(|d| chrono::DateTime::parse_from_rfc2822(d.to_str().ok()?).ok());
            let now = date.map_or_else(|| chrono::Utc::now().timestamp(), |d| d.timestamp());
            let json = r.text().await.map_err(|e| e.without_url().to_string())?;
            let (page, roster) = profixio::parse_game(&json, m, now.max(0) as u64).ok_or("not a game")?;
            return Ok((page, Some(roster).filter(|r| !r.teams.is_empty())));
        }
        Err("refused".into())
    }

    async fn genius(&mut self, lists: &Lists) -> Result<Read, String> {
        let mut ask = client().get(format!("{}/data/{}/data.json", at(GENIUS), self.game));
        if let Some((tag, _)) = &self.tag {
            ask = ask.header("If-None-Match", tag);
        }
        let r = ask.send().await.map_err(|e| e.without_url().to_string())?;
        match r.status().as_u16() {
            304 if self.tag.is_some() => Ok(self.tag.as_ref().expect("just seen").1.clone()),
            // the table has not begun; once it has, this is an error like any other (#613)
            403 | 404 if !self.begun => {
                if self.listed.as_ref().is_none_or(|(_, read)| read.elapsed() >= LIST_FOR) {
                    let (all, missing) = schedules(&lists.genius).await?;
                    let page = all.into_iter().find(|(_, g)| g.id == self.game).map(|(day, g)| {
                        let (home, away) = feed::codes(&g.home, &g.away);
                        Page {
                            home: Some(feed::Team { name: g.home, code: home }),
                            away: Some(feed::Team { name: g.away, code: away }),
                            period: Some(0),
                            start: Some(format!("{day} {}", g.time)),
                            ..Page::default()
                        }
                    });
                    if page.is_none() && missing {
                        return Err("not in the leagues' lists that could be read".into());
                    }
                    self.listed = Some((page, Instant::now()));
                }
                let page = self.listed.as_ref().and_then(|(p, _)| p.clone());
                page.map(|p| (p, None)).ok_or_else(|| "no such game in the leagues' lists".into())
            }
            200 => {
                let tag = r.headers().get("etag").and_then(|t| t.to_str().ok()).map(String::from);
                let json = r.text().await.map_err(|e| e.without_url().to_string())?;
                let (mut page, roster) = genius::parse_game(&json).ok_or("not a game")?;
                self.begun = true;
                page.start = self.listed.as_ref().and_then(|(p, _)| p.as_ref()?.start.clone());
                let read = (page, Some(roster));
                self.tag = tag.map(|t| (t, read.clone()));
                Ok(read)
            }
            n => Err(format!("HTTP {n}")),
        }
    }
}

/// Runs for ever: follows whatever game the hub has chosen (`MATCH GAME`) while a site feeds the game
/// time or the match data; the screens get the changes. Else nothing is read. The line-up is match data.
pub async fn run(s: Shared, lists: Lists) {
    let mut every = tokio::time::interval(POLL);
    every.set_missed_tick_behavior(MissedTickBehavior::Delay);
    // The game followed and the hub's count of game changes: a change starts afresh (no page, no line-up).
    let mut following = (Source::default(), String::new(), 0);
    let mut reader = Reader::new("");
    let pushed = Arc::new(Notify::new());
    let mut last: Option<Page> = None;
    let mut had: Option<Roster> = None;
    let mut read = Instant::now();
    loop {
        tokio::select! {
            _ = every.tick() => {}
            _ = pushed.notified() => tokio::time::sleep(APART).await,
        }
        let mut now = Follows::default();
        s.act(|hub, _| {
            now = hub.follows();
            Out::default()
        })
        .await;
        let Some(game) = now.game else {
            // nobody listens for pushes of a game that is not followed
            reader.pushes.take().inspect(|p| p.abort());
            continue;
        };
        let site = now.source;
        if (site, &game, now.switches) != (following.0, &following.1, following.2) {
            following = (site, game.clone(), now.switches);
            reader = Reader::new(&game);
            reader.begun = now.begun;
            (last, had) = (None, None);
        }
        if last.as_ref().is_some_and(|p| p.final_) && read.elapsed() < FINAL_EVERY {
            continue;
        }
        if site == Source::Ovr && now.lineup {
            ovr_lineup(&s, &mut reader, last.as_ref().is_some_and(|p| !p.events.is_empty())).await;
        }

        let t0 = Instant::now();
        read = t0;
        match reader.read(site, &lists, &pushed).await {
            Ok((mut page, roster)) => {
                if site != Source::Ovr {
                    // these do not say when they were changed: when it was seen here
                    page.updated = last.as_ref().and_then(|l| l.updated.clone());
                    if last.as_ref() != Some(&page) {
                        page.updated = Some(chrono::Local::now().format("%Y-%m-%d %H:%M:%S").to_string());
                    }
                }
                if last.as_ref().is_none_or(|l| l.updated != page.updated) {
                    eprintln!("{}: game {game}: {} ({} ms)", site.word(), summary(last.as_ref(), &page), t0.elapsed().as_millis());
                }
                last = Some(page.clone());
                let lineup = roster.filter(|r| now.lineup && had.as_ref() != Some(r));
                if let Some(r) = &lineup {
                    had = Some(r.clone());
                    log_lineup(site, &game, r);
                }
                s.act(|hub, _| {
                    if let Some(r) = lineup {
                        hub.feed_roster(site, &game, r);
                    }
                    hub.feed_page(site, &game, page)
                })
                .await;
            }
            Err(e) => {
                eprintln!("{}: game {game}: {e}", site.word());
                s.act(|hub, _| hub.feed_failed(site, &game)).await;
            }
        }
    }
}

fn log_lineup(site: Source, game: &str, r: &Roster) {
    let players: usize = r.teams.iter().map(|t| t.players.len()).sum();
    eprintln!("{}: game {game}: line-up, {} teams, {players} players", site.word(), r.teams.len());
}

async fn ovr_lineup(s: &Shared, reader: &mut Reader, started: bool) {
    let game = reader.game.clone();
    let due = match reader.roster {
        None => true,
        Some((read, at)) => (!read || !started) && at.elapsed() >= LINEUP_EVERY,
    };
    if !due {
        return;
    }
    let r =
        get(&format!("{}/Game/LineUps/{game}", at(OVR))).await.and_then(|b| ovr::parse_lineup(&b).ok_or_else(|| "not a line-up page".to_string()));
    match r {
        Ok(r) => {
            log_lineup(Source::Ovr, &game, &r);
            s.act(|hub, _| {
                hub.feed_roster(Source::Ovr, &game, r);
                Out::default()
            })
            .await;
            reader.roster = Some((true, Instant::now()));
        }
        Err(e) => {
            eprintln!("ovr: game {game}: line-up: {e}");
            reader.roster = Some((reader.roster.is_some_and(|r| r.0), Instant::now()));
        }
    }
}

/// Listens on Profixio's push connection (the Pusher protocol) for what happens in a game, and says so: the game is then read as at
/// any other time. When the connection cannot be had the game is still read every 10 s.
async fn listen(key: String, game: String, pushed: Arc<Notify>) {
    let url = format!("wss://www.profixio.com/ws/app/{key}?protocol=7&client=ovdj&version=1.0&flash=false");
    let mut wait = 5;
    loop {
        if let Ok(Ok((mut ws, _))) = tokio::time::timeout(Duration::from_secs(10), tokio_tungstenite::connect_async(&url)).await {
            // the site pings, or answers a ping, well within this
            while let Ok(Some(Ok(m))) = tokio::time::timeout(Duration::from_secs(90), ws.next()).await {
                let Message::Text(t) = m else { continue };
                let v: serde_json::Value = serde_json::from_str(&t).unwrap_or_default();
                let answer = match v["event"].as_str() {
                    Some("pusher:connection_established") => {
                        wait = 5;
                        Some(serde_json::json!({"event": "pusher:subscribe", "data": {"auth": "", "channel": format!("emp.{game}")}}))
                    }
                    Some("pusher:ping") => Some(serde_json::json!({"event": "pusher:pong", "data": {}})),
                    Some(e) if !e.starts_with("pusher") => {
                        pushed.notify_one();
                        None
                    }
                    _ => None,
                };
                if let Some(a) = answer
                    && ws.send(Message::text(a.to_string())).await.is_err()
                {
                    break;
                }
            }
            // what was missed meanwhile
            pushed.notify_one();
        }
        tokio::time::sleep(Duration::from_secs(wait)).await;
        wait = (wait * 2).min(300);
    }
}

async fn get(url: &str) -> Result<String, String> {
    let r = client().get(url).send().await.map_err(|e| e.without_url().to_string())?;
    if !r.status().is_success() {
        return Err(format!("HTTP {}", r.status()));
    }
    r.text().await.map_err(|e| e.without_url().to_string())
}

/// For the log: counts and types, no names.
fn summary(before: Option<&Page>, page: &Page) -> String {
    let (mut new, mut fixed, mut gone) = (Vec::new(), Vec::new(), Vec::new());
    for c in feed::diff(before.map_or(&[][..], |p| &p.events[..]), &page.events) {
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
