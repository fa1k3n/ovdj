//! Profixio (#467), handball and the lower leagues of basketball: a match page, the JSON it reads the game from, and a day's list of
//! games, parsed into the feed's plain data. No I/O: the fetcher ([`crate::feed_fetch`]) or a test hands in the text.
//!
//! The match page has the signed address of the JSON, good for some hours, and the teams' names, which the JSON has not.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::feed::*;
use crate::html::unescape;
use crate::words::mmss;

/// What a match page says that the JSON does not.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Match {
    /// The JSON's address, signed.
    pub resync: String,
    /// The key for the site's push connection, when it has one.
    pub key: Option<String>,
    /// The teams' ids and names, home first.
    pub teams: [(u64, String); 2],
    /// `2026-12-26 13:15`
    pub start: Option<String>,
}

/// A string of JavaScript, up to its end quote.
fn js_string(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut c = s.chars();
    loop {
        match c.next()? {
            '\'' => return Some(out),
            '\\' => match c.next()? {
                'u' => {
                    let hex: String = c.by_ref().take(4).collect();
                    // the site writes only quotes, ampersands and the like so
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                'n' => out.push('\n'),
                x => out.push(x),
            },
            x => out.push(x),
        }
    }
}

/// The text of the element that has `mark` among its attributes.
fn text_at(html: &str, mark: &str) -> Option<String> {
    let rest = &html[html.find(mark)? + mark.len()..];
    let rest = &rest[rest.find('>')? + 1..];
    let t = rest[..rest.find('<')?].split_whitespace().collect::<Vec<_>>().join(" ");
    (!t.is_empty()).then_some(t)
}

/// The texts of a page, one after another.
fn texts(html: &str) -> impl Iterator<Item = &str> {
    html.split('>').map(|s| s.split('<').next().unwrap_or_default().trim())
}

fn is_date(s: &str) -> bool {
    s.len() == 10 && s.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

fn is_time(s: &str) -> bool {
    s.len() == 5 && is_clock(s)
}

/// A match page; None when it is not one, or has no JSON to read.
pub fn parse_match(html: &str) -> Option<Match> {
    let html = unescape(html);
    const HEAD: &str = "matchLive(JSON.parse('";
    let live: Value = serde_json::from_str(&js_string(&html[html.find(HEAD)? + HEAD.len()..])?).ok()?;
    let resync = live["resyncUrl"].as_str()?.to_string();
    let team = |k: &str| {
        let id = live[k].as_u64()?;
        Some((id, text_at(&html, &format!("/teams/{id}\"")).unwrap_or_default()))
    };
    let key = html.split_once("name=\"reverb-key\" content=\"").and_then(|(_, r)| r.split('"').next()).map(String::from);
    let key = key.filter(|k| !k.is_empty() && k.bytes().all(|b| b.is_ascii_alphanumeric()));
    let day = texts(&html).find(|t| is_date(t));
    let time = texts(&html).find(|t| is_time(t));
    let start = day.zip(time).map(|(d, t)| format!("{d} {t}"));
    Some(Match { resync, key, teams: [team("homeWebid")?, team("awayWebid")?], start })
}

fn on(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64() != Some(0.0),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

fn num(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|n| u32::try_from(n).ok()).or_else(|| v.as_str()?.trim().parse().ok())
}

/// `26.51`, minutes and seconds into the period.
fn into_period(v: &Value) -> Option<u32> {
    let (m, s) = v.as_str()?.split_once('.')?;
    let (m, s): (u32, u32) = (m.parse().ok()?, s.parse().ok()?);
    (m <= 200 && s < 60).then_some(m * 60 + s)
}

/// `Anna Maria Testsson`: the last word is the last name.
fn player(v: &Value) -> Option<Player> {
    let number = num(&v["number"])?;
    let name = v["name"].as_str().unwrap_or_default().trim();
    let (first, last) = name.rsplit_once(' ').unwrap_or(("", name));
    Some(Player { number, first: first.trim().into(), last: last.into() })
}

/// Where each period begins on the total clock, from how long those before it were.
struct Times {
    lengths: BTreeMap<u32, u32>,
    usual: u32,
}

impl Times {
    fn length(&self, p: u32) -> u32 {
        self.lengths.get(&p).copied().unwrap_or(self.usual)
    }
    fn start(&self, p: u32) -> u32 {
        (1..p.min(20)).map(|p| self.length(p)).sum()
    }
}

/// The game's JSON, read at `now` (seconds since 1970, by the site's own clock); None when it is not one.
pub fn parse_game(json: &str, of: &Match, now: u64) -> Option<(Page, Roster)> {
    let v: Value = serde_json::from_str(json).ok()?;
    let state = v["gamestate"].as_object().map(|_| &v["gamestate"]).unwrap_or(&Value::Null);
    let mut all: Vec<&Value> = v["events"].as_array()?.iter().filter(|e| e["id"].is_u64()).collect();
    all.sort_by_key(|e| (e["sortOrder"].as_u64().unwrap_or(0), e["id"].as_u64()));
    let period_of = |e: &Value| num(&e["period"]).filter(|p| (1..=20).contains(p)).unwrap_or(1);
    let begins = |e: &Value| on(&e["startsMatch"]) || on(&e["startsPeriod"]) || on(&e["startsExtraPeriod"]);
    let ends = |e: &Value| on(&e["stopsPeriod"]) || on(&e["stopsMatch"]) || on(&e["stopsExtraPeriod"]);

    let begun = all.iter().filter(|e| begins(e)).map(|e| period_of(e)).max().unwrap_or(0);
    let over = |p: u32| all.iter().any(|e| ends(e) && period_of(e) == p);
    let final_ = v["state"] == "full_time" || on(&state["finished"]) || all.iter().any(|e| on(&e["stopsMatch"]));

    let minutes = |v: &Value| num(v).filter(|m| (1..=60).contains(m)).map(|m| m * 60);
    let usual = minutes(&state["periodLength"]);
    let mut times = Times { lengths: BTreeMap::new(), usual: usual.unwrap_or(1800) };
    if let Some((was, now)) = minutes(&state["periodLengthPrevious"]).zip(num(&state["period"])).filter(|(_, p)| (2..=20).contains(p)) {
        times.lengths.extend((1..now).map(|p| (p, was)));
    }
    for e in all.iter().filter(|e| ends(e)) {
        if let Some(s) = num(&e["secondsSinceStartOfPeriod"]).filter(|s| (60..=7200).contains(s)) {
            times.lengths.insert(period_of(e), s);
        }
    }
    let at = |e: &Value| {
        let p = period_of(e);
        times.start(p) + into_period(&e["timeInPeriod"]).unwrap_or(0) + into_period(&e["overtimeInperiod"]).unwrap_or(0)
    };
    // Overtime begins with an event of its own: before one there is none.
    let extra = all.iter().filter(|e| on(&e["startsExtraPeriod"])).map(|e| period_of(e)).min();
    let extra = extra.or(on(&state["inExtraPeriod"]).then(|| num(&state["period"])).flatten());
    let regular = extra.map_or(u32::MAX, |p| p.saturating_sub(1).max(1));

    let mut names = [of.teams[0].1.clone(), of.teams[1].1.clone()];
    let side = |id: &Value| of.teams.iter().position(|(t, _)| id.as_u64() == Some(*t));
    for e in &all {
        if let (Some(i), Some(n)) = (side(&e["teamId"]), e["teamName"].as_str())
            && names[i].is_empty()
        {
            names[i] = n.trim().into();
        }
    }
    let code = codes(&names[0], &names[1]);
    let code = [code.0, code.1];

    let mut events = Vec::new();
    for e in &all {
        // a line-up being filled in, and the periods, which the page has of its own
        let skip = ["setsCurrentPlayer", "isActivatingOnePlayer", "isTeamLineupMultiplePersons", "switches2Players", "startsPenaltyCompetition"];
        if begins(e) || ends(e) || skip.iter().any(|k| on(&e[*k])) {
            continue;
        }
        let own = side(&e["teamId"]);
        let who = player(&e["person"]);
        let score = (num(&e["currentScore"]["home"]).unwrap_or(0), num(&e["currentScore"]["away"]).unwrap_or(0));
        let says = || {
            let of = |k: &str| e[k].as_str().unwrap_or_default().trim();
            [of("description"), of("comment")].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(": ")
        };
        let goals = num(&e["goals"]).filter(|g| (1..=3).contains(g) && !on(&e["isShootoutRound"]));
        let (mut team, period, clock) = (own, period_of(e), at(e));
        let kind = if let Some(points) = goals {
            let situation = if on(&e["isPenaltyGoal"]) {
                "7M".to_string()
            } else if points > 1 {
                format!("{points}P")
            } else {
                String::new()
            };
            let other = on(&e["pointForOtherTeam"]);
            if other {
                team = own.map(|i| 1 - i);
            }
            Kind::Goal { score, points, situation, scorer: who.filter(|_| !other), assists: player(&e["person2"]).into_iter().collect() }
        } else if on(&e["isExpulsion"]) && !on(&e["penalty"]["fullTimeExpulsion"]) {
            let start = times.start(period);
            let long = num(&e["penalty"]["durationSeconds"]).filter(|s| *s <= 3600).unwrap_or(120);
            let from = num(&e["penalty"]["startSeconds"]).filter(|s| *s <= 7200).map_or(clock, |s| start + s);
            let to = num(&e["penalty"]["endSeconds"]).filter(|s| *s <= 7200).map_or(from + long, |s| start + s);
            let minutes = long / 60;
            Kind::Penalty { penalty: format!("{minutes} min"), minutes, player: who, reason: says(), from: Some(mmss(from)), to: Some(mmss(to)) }
        } else if on(&e["timeout"]) {
            Kind::Timeout
        } else if on(&e["isPersonFoul"]) || on(&e["isTeamFoul"]) {
            Kind::Foul { player: who, reason: says() }
        } else {
            Kind::Other { text: says(), players: who.into_iter().collect() }
        };
        let team = team.map(|i| code[i].clone()).unwrap_or_default();
        events.push(Event { id: format!("p{}", e["id"]), period, clock: mmss(clock), team, kind });
    }
    events.sort_by_key(|e: &Event| secs(&e.clock));

    let last = all.iter().filter(|e| period_of(e) == begun).map(|e| at(e)).max();
    let clock = match begun {
        0 => None,
        p if over(p) => Some(times.start(p) + times.length(p)),
        p => last.max(ticks(state, p, now, &times)),
    };
    let current = &state["currentScore"];
    let team = |i: usize| (!names[i].is_empty()).then(|| Team { name: names[i].clone(), code: code[i].clone() });
    let page = Page {
        home: team(0),
        away: team(1),
        score: num(&current["homeGoals"]).zip(num(&current["awayGoals"])),
        period: Some(begun),
        regular,
        clock: clock.map(mmss),
        total: true,
        span: (begun > 0 && (usual.is_some() || (1..=begun).all(|p| times.lengths.contains_key(&p))))
            .then(|| (times.start(begun), times.length(begun))),
        final_,
        start: of.start.clone(),
        events,
        ..Page::default()
    };
    Some((page, roster(&v, of, &names)))
}

/// The clock while a period is played, as the site's own page counts it: from when the period began. It stops a second before the
/// period's end: that it is over is for the table to say.
fn ticks(state: &Value, period: u32, now: u64, times: &Times) -> Option<u32> {
    if !on(&state["clock"]) || on(&state["finished"]) || state["timerRunning"] == false || num(&state["period"]) != Some(period) {
        return None;
    }
    let time = |v: &Value| v.as_f64().filter(|t| *t > 0.0);
    let began = time(&state["periodStartTime"])?;
    let gone = time(&state["periodPausedAt"]).unwrap_or(now as f64) - began - state["addSeconds"].as_f64().unwrap_or(0.0);
    (gone >= 0.0).then(|| times.start(period) + (gone as u32).min(times.length(period).saturating_sub(1)))
}

fn roster(v: &Value, of: &Match, names: &[String; 2]) -> Roster {
    let all = v["lineup"].as_array().map_or(&[][..], |l| &l[..]);
    let lineup = |i: usize| {
        let own = || all.iter().filter(move |p| p["webTeamId"].as_u64() == Some(of.teams[i].0));
        let mut players: Vec<Rostered> = own()
            .filter(|p| p["type"] == "player")
            .filter_map(|p| {
                let position = if on(&p["isKeeper"]) { Position::Goalie } else { Position::Player };
                Some(Rostered { player: player(p)?, position, line: None })
            })
            .collect();
        players.sort_by_key(|p| p.player.number);
        let name = |p: &Value| p["name"].as_str().unwrap_or_default().trim().to_string();
        // the leaders are A to E
        let mut coaches: Vec<(String, String)> = own()
            .filter(|p| p["type"] == "staff")
            .map(|p| (p["abr"].as_str().unwrap_or_default().into(), name(p)))
            .filter(|(_, n)| !n.is_empty())
            .collect();
        coaches.sort_by(|a, b| a.0.cmp(&b.0));
        Lineup { name: names[i].clone(), players, coaches }
    };
    if all.is_empty() {
        return Roster::default();
    }
    Roster { teams: vec![lineup(0), lineup(1)], referees: Vec::new(), linesmen: Vec::new() }
}

/// A day's list on a federation's page; None when it is not such a page.
pub fn parse_games(html: &str) -> Option<Vec<Listed>> {
    if !html.contains("lx.federation.matches") {
        return None;
    }
    let html = unescape(html);
    let mut out = Vec::new();
    for row in html.split("wire:key=\"listkamp_").skip(1) {
        let id: String = row.chars().take_while(char::is_ascii_digit).collect();
        let teams: Vec<String> = row.split("/teams/").skip(1).filter_map(|r| text_at(r, "\"")).collect();
        let (Some(home), Some(away)) = (teams.first(), teams.get(1)) else { continue };
        let goals = |k: &str| row.split_once(k).and_then(|(_, r)| r.split('\'').nth(1)?.parse().ok());
        out.push(Listed {
            time: texts(row).find(|t| is_time(t)).unwrap_or_default().into(),
            home: home.clone(),
            away: away.clone(),
            league: row.split_once("/lx/competition/").and_then(|(_, r)| text_at(r, "\"")).unwrap_or_default(),
            arena: row.split_once("/facility/").and_then(|(_, r)| text_at(r, "\"")).unwrap_or_default(),
            result: row.contains("hasResult: true").then(|| goals("homegoals:").zip(goals("awaygoals:"))).flatten(),
            id,
        });
    }
    out.retain(|g: &Listed| !g.id.is_empty());
    out.sort_by_key(|g| minutes_of(&g.time));
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MATCH: &str = include_str!("../tests/feed/profixio-match.html");
    const LIVE: &str = include_str!("../tests/feed/profixio-live.json");
    const FINAL: &str = include_str!("../tests/feed/profixio-final.json");
    const GAMES: &str = include_str!("../tests/feed/profixio-games.html");

    fn live(change: impl FnOnce(&mut Value), now: u64) -> Page {
        let mut v: Value = serde_json::from_str(LIVE).unwrap();
        change(&mut v);
        parse_game(&v.to_string(), &parse_match(MATCH).unwrap(), now).unwrap().0
    }

    /// Requirements: RP-216.
    #[test]
    fn a_match_page() {
        let m = parse_match(MATCH).unwrap();
        assert_eq!(m.resync, "https://www.profixio.com/app/api/emp/7000001/0?expires=1798585200&signature=00ff");
        assert_eq!(m.teams, [(101, "IK Testhof".into()), (102, "Provstads HK".into())]);
        assert_eq!((m.key.as_deref(), m.start.as_deref()), (Some("tEsT01"), Some("2026-12-26 13:15")));
        assert_eq!(parse_match("<html><body>404</body></html>"), None);
    }

    /// Requirements: RP-216.
    #[test]
    fn a_live_match() {
        let page = live(|_| {}, 0);
        assert_eq!((page.home.unwrap().code, page.away.unwrap().code), ("TES".into(), "PRO".into()));
        assert_eq!((page.score, page.period, page.clock.as_deref(), page.final_), (Some((9, 5)), Some(1), Some("18:10"), false));
        let first = &page.events[0];
        assert_eq!((first.clock.as_str(), first.team.as_str(), first.kind.name()), ("01:53", "TES", "goal"), "no line-up and no start among them");
        let of = |k: &str| page.events.iter().filter(|e| e.kind.name() == k).count();
        assert_eq!((of("goal"), of("timeout"), of("gk_in")), (14, 1, 0));
        let Kind::Penalty { penalty, minutes, player: Some(p), reason, from, to } = &page.events[1].kind else { panic!() };
        assert_eq!((penalty.as_str(), *minutes, p.number, reason.as_str()), ("2 min", 2, 8, "Utvisning"));
        assert_eq!((from.as_deref(), to.as_deref()), (Some("02:41"), Some("04:41")));
        assert!(page.events.iter().any(|e| matches!(&e.kind, Kind::Goal { situation, points: 1, .. } if situation == "7M")));
    }

    /// Requirements: RP-216. How long the period is, when the site says it; else the format's holds (#870).
    #[test]
    fn a_length_that_the_site_does_not_say_is_not_made_up() {
        let page = live(|_| {}, 0);
        assert_eq!((page.total, page.span), (true, Some((0, 1800))));
        let page = live(|v| drop(v["gamestate"].as_object_mut().unwrap().remove("periodLength")), 0);
        assert_eq!((page.total, page.span, page.clock.as_deref()), (true, None, Some("18:10")));
    }

    /// Requirements: RP-216. The clock goes on between two events, and is not over before the table says so.
    #[test]
    fn the_clock_of_a_live_match() {
        let clock = |change: fn(&mut Value), now: u64| live(change, now).clock.unwrap();
        let began = 1_798_288_000;
        assert_eq!(clock(|_| {}, began + 1200), "20:00");
        assert_eq!(clock(|_| {}, began + 5000), "29:59");
        assert_eq!(clock(|_| {}, began + 60), "18:10", "never before the last event");
        assert_eq!(clock(|v| v["gamestate"]["periodPausedAt"] = 1_798_289_150u64.into(), began + 5000), "19:10");
        assert_eq!(clock(|v| v["gamestate"]["timerRunning"] = false.into(), began + 1200), "18:10");
    }

    /// Requirements: RP-216.
    #[test]
    fn before_the_start_there_is_no_period() {
        let page = live(|v| v["events"].as_array_mut().unwrap().retain(|e| e["setsCurrentPlayer"] == true), 0);
        assert_eq!((page.period, page.clock, page.span, page.events.len()), (Some(0), None, None, 0));
    }

    /// Requirements: RP-216.
    #[test]
    fn a_final_match_and_its_line_up() {
        let (page, roster) = parse_game(FINAL, &parse_match(MATCH).unwrap(), 0).unwrap();
        assert_eq!((page.score, page.period, page.clock.as_deref(), page.final_), (Some((30, 25)), Some(2), Some("60:00"), true));
        let spans: Vec<_> = page
            .events
            .iter()
            .filter_map(|e| if let Kind::Penalty { from, to, .. } = &e.kind { Some((e.period, from.clone()?, to.clone()?)) } else { None })
            .collect();
        assert_eq!(spans.len(), 8);
        assert!(spans.contains(&(2, "32:08".into(), "34:08".into())), "in the 2nd half: {spans:?}");
        let [home, away] = &roster.teams[..] else { panic!() };
        assert_eq!((home.name.as_str(), home.players.len(), away.players.len(), home.coaches.len()), ("IK Testhof", 16, 16, 5));
        assert_eq!(home.players.iter().filter(|p| p.position == Position::Goalie).count(), 2);
        assert_eq!(home.coaches[0].0, "A");
    }

    /// Requirements: RP-216. A goal for the other team counts for them, and an overtime is one whatever its number.
    #[test]
    fn own_goals_and_overtime() {
        let page = live(
            |v| {
                let mut e = v["events"].as_array().unwrap().iter().find(|e| e["goals"] == 1 && e["teamId"] == 101).unwrap().clone();
                (e["id"], e["pointForOtherTeam"], e["sortOrder"]) = (1.into(), true.into(), 9_000_000.into());
                v["events"].as_array_mut().unwrap().push(e);
            },
            0,
        );
        let e = page.events.iter().find(|e| e.id == "p1").unwrap();
        assert!(e.team == "PRO" && matches!(e.kind, Kind::Goal { scorer: None, .. }));
        let extra = r#"{"gamestate":{"period":3,"periodLength":5,"periodLengthPrevious":30},"lineup":[],"events":[
            {"id":1,"sortOrder":1,"startsMatch":true,"period":1,"timeInPeriod":"0.00"},
            {"id":2,"sortOrder":2,"stopsPeriod":true,"period":2,"timeInPeriod":"30.00","secondsSinceStartOfPeriod":1800},
            {"id":3,"sortOrder":3,"startsExtraPeriod":true,"period":3,"timeInPeriod":"0.00"},
            {"id":4,"sortOrder":4,"goals":1,"teamId":102,"period":3,"timeInPeriod":"1.05","currentScore":{"home":20,"away":21}}]}"#;
        let (page, roster) = parse_game(extra, &parse_match(MATCH).unwrap(), 0).unwrap();
        assert_eq!((page.period, page.regular, page.clock.as_deref()), (Some(3), 2, Some("61:05")));
        assert_eq!(page.span, Some((3600, 300)), "the overtime, as the site has it (#870)");
        assert!(roster.teams.is_empty());
    }

    /// Requirements: RP-216.
    #[test]
    fn a_days_list() {
        let all = parse_games(GAMES).unwrap();
        let of = |g: &Listed| format!("{} {} {}-{} {} {:?}", g.id, g.time, g.home, g.away, g.arena, g.result);
        let lines: Vec<String> = all.iter().map(of).collect();
        assert!(lines.contains(&"7000001 13:15 IK Testhof-Provstads HK Testhallen 1 Some((30, 25))".into()), "{lines:?}");
        assert!(lines.iter().any(|l| l.starts_with("7000003 01:00 Skissby HK-Mallinge IF") && l.ends_with("None")), "{lines:?}");
        assert_eq!(all.len(), 3);
        assert_eq!(all.iter().find(|g| g.id == "7000001").unwrap().league, "Herrar - Handbollsligan herr");
        assert_eq!(parse_games("<html></html>"), None);
    }
}
