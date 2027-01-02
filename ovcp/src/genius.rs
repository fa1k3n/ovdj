//! Genius Sports (FIBA LiveStats), basketball (#467): a game's public JSON and the league's list of games, parsed into the feed's
//! plain data. No I/O: the fetcher ([`crate::feed_fetch`]) or a test hands in the text.
//!
//! A game has no JSON before its table has begun. The clock counts a period down there; here it runs over the whole game.

use std::collections::HashMap;

use serde_json::Value;

use crate::feed::*;
use crate::html::{Tok, tokens};
use crate::words::mmss;

/// A number, also when it is written as text.
fn num(v: &Value) -> Option<u32> {
    v.as_u64().and_then(|n| u32::try_from(n).ok()).or_else(|| v.as_str()?.trim().parse().ok())
}

fn text(v: &Value) -> String {
    v.as_str().unwrap_or_default().trim().to_string()
}

/// `09:57`, and nothing else.
fn time(v: &Value) -> Option<u32> {
    v.as_str().filter(|s| is_clock(s)).map(secs)
}

/// How long the periods are, and how many come before overtime.
struct Times {
    regular: u32,
    length: u32,
    overtime: u32,
    /// The site says how long they are, and how long an overtime is.
    said: (bool, bool),
}

impl Times {
    fn of(v: &Value) -> Times {
        let of = |k: &str| num(&v[k]).filter(|m| (1..=60).contains(m));
        let minutes = |k: &str, or: u32| of(k).unwrap_or(or) * 60;
        Times {
            regular: num(&v["periodsMax"]).filter(|n| (1..=8).contains(n)).unwrap_or(4),
            length: minutes("periodLengthREGULAR", 10),
            overtime: minutes("periodLengthOVERTIME", 5),
            said: (of("periodLengthREGULAR").is_some(), of("periodLengthOVERTIME").is_some()),
        }
    }

    /// The period's number over the whole game: an overtime comes after the others, whether the site begins again at 1 or not.
    fn period(&self, v: &Value) -> Option<u32> {
        let n = num(&v["period"]).filter(|n| *n <= 40)?;
        Some(if v["periodType"] == "OVERTIME" && n <= self.regular { self.regular + n } else { n })
    }

    /// The total game time where a period begins, and how long it is.
    fn span(&self, p: u32) -> (u32, u32) {
        let before = p.saturating_sub(1);
        if p <= self.regular {
            (before * self.length, self.length)
        } else {
            (self.regular * self.length + (before - self.regular) * self.overtime, self.overtime)
        }
    }

    /// The total game time with `left` to go of a period.
    fn total(&self, p: u32, left: u32) -> u32 {
        let (from, length) = self.span(p);
        from + length.saturating_sub(left)
    }
}

fn player(v: &Value) -> Option<Player> {
    let number = num(&v["shirtNumber"])?;
    Some(Player { number, first: text(&v["firstName"]), last: text(&v["familyName"]) })
}

/// A game's JSON; None when it is not one.
pub fn parse_game(json: &str) -> Option<(Page, Roster)> {
    let v: Value = serde_json::from_str(json).ok()?;
    let (home, away) = (v["tm"]["1"].as_object()?, v["tm"]["2"].as_object()?);
    let plays = v["pbp"].as_array()?;
    let times = Times::of(&v);
    let get = |t: &serde_json::Map<String, Value>, k: &str| t.get(k).map(text).unwrap_or_default();
    let names = (get(home, "name"), get(away, "name"));
    let short = (get(home, "shortName"), get(away, "shortName"));
    let code = if short.0.is_empty() || short.1.is_empty() || short.0 == short.1 { codes(&names.0, &names.1) } else { short };

    // Who passed, by the shot's number.
    let mut passes: HashMap<u32, Player> = HashMap::new();
    // The last period that has begun: the site turns to the next one in the break.
    let (mut begun, mut over) = (0, false);
    for e in plays {
        match (e["actionType"].as_str(), e["subType"].as_str()) {
            (Some("assist"), _) => {
                if let (Some(shot), Some(p)) = (num(&e["previousAction"]), player(e)) {
                    passes.insert(shot, p);
                }
            }
            (Some("period"), Some("start")) => begun = begun.max(times.period(e).unwrap_or(0)),
            (Some("game"), Some("end")) => over = true,
            _ => {}
        }
    }

    let mut events = Vec::new();
    // newest first, as the site has them
    for e in plays.iter().rev() {
        let team = match num(&e["tno"]) {
            Some(1) => &code.0,
            Some(2) => &code.1,
            _ => continue,
        };
        let (Some(action), Some(id), Some(period)) = (e["actionType"].as_str(), num(&e["actionNumber"]), times.period(e)) else { continue };
        let Some(left) = time(&e["gt"]) else { continue };
        let went_in = num(&e["scoring"]) == Some(1) && num(&e["success"]) == Some(1);
        let worth = match action {
            "3pt" => Some((3, "3P")),
            "2pt" => Some((2, "2P")),
            "freethrow" => Some((1, "FT")),
            _ => None,
        };
        let kind = match (action, worth.filter(|_| went_in)) {
            (_, Some((points, situation))) => {
                let (Some(h), Some(a)) = (num(&e["s1"]), num(&e["s2"])) else { continue };
                let assists = passes.get(&id).cloned().into_iter().collect();
                Kind::Goal { score: (h, a), points, situation: situation.into(), scorer: player(e), assists }
            }
            ("foul", _) => Kind::Foul { player: player(e), reason: text(&e["subType"]) },
            ("timeout", _) => Kind::Timeout,
            _ => continue,
        };
        events.push(Event { id: format!("g{id}"), period, clock: mmss(times.total(period, left)), team: team.clone(), kind });
    }
    events.sort_by_key(|e: &Event| secs(&e.clock));

    let shown = times.period(&v).unwrap_or(0);
    let left = time(&v["clock"]);
    let clock = match begun {
        0 => None,
        p if shown > p => Some(times.total(p, 0)),
        p => left.map(|l| times.total(p, l)),
    };
    let score = |t: &serde_json::Map<String, Value>| t.get("score").and_then(num);
    let team = |name: String, code: &str| (!name.is_empty()).then(|| Team { name, code: code.into() });
    let page = Page {
        score: score(home).zip(score(away)),
        period: Some(begun),
        regular: times.regular,
        clock: clock.map(mmss),
        total: true,
        span: (begun > 0 && times.said.0 && (begun <= times.regular || times.said.1)).then(|| times.span(begun)),
        final_: over,
        home: team(names.0, &code.0),
        away: team(names.1, &code.1),
        events,
        ..Page::default()
    };
    Some((page, roster(&v)))
}

fn roster(v: &Value) -> Roster {
    let lineup = |t: &Value| {
        let mut players: Vec<Rostered> = t["pl"]
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(_, p)| Some(Rostered { player: player(p)?, position: Position::Player, line: None }))
            .collect();
        players.sort_by_key(|p| p.player.number);
        let coaches = [("Coach", "coach"), ("Assistant coach", "assistcoach1"), ("Assistant coach", "assistcoach2")];
        let coaches = coaches.into_iter().map(|(role, k)| (role.to_string(), text(&t[k]))).filter(|(_, n)| !n.is_empty()).collect();
        Lineup { name: text(&t["name"]), players, coaches }
    };
    let referees = v["officials"].as_object().into_iter().flatten().filter(|(k, _)| k.starts_with("referee")).filter_map(|(_, r)| {
        let name = format!("{} {}", text(&r["firstName"]), text(&r["familyName"])).trim().to_string();
        (!name.is_empty()).then_some(name)
    });
    Roster { teams: vec![lineup(&v["tm"]["1"]), lineup(&v["tm"]["2"])], referees: referees.collect(), linesmen: Vec::new() }
}

/// `Dec 29, 2026, 7:04 PM` → `2026-12-29`, `19:04`.
fn when(s: &str) -> Option<(String, String)> {
    let mut parts = s.split(',').map(str::trim);
    let (day, year, clock) = (parts.next()?, parts.next()?, parts.next()?);
    let (month, day) = day.split_once(' ')?;
    let month = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].iter().position(|m| month.starts_with(m))? + 1;
    let (time, half) = clock.split_once(' ')?;
    let (h, m) = time.split_once(':')?;
    let (h, m, day, year): (u32, u32, u32, u32) = (h.parse().ok()?, m.parse().ok()?, day.trim().parse().ok()?, year.parse().ok()?);
    if h > 12 || m > 59 {
        return None;
    }
    let h = h % 12 + if half.eq_ignore_ascii_case("PM") { 12 } else { 0 };
    Some((format!("{year}-{month:02}-{day:02}"), format!("{h:02}:{m:02}")))
}

/// A league's page with all its games: each with its day. None when it is not such a page.
pub fn parse_schedule(html: &str) -> Option<Vec<(String, Listed)>> {
    let toks = tokens(html);
    let class = |attrs: &str, c: &str| attrs.contains("class") && attrs.contains(c);
    let mut out: Vec<(String, Listed)> = Vec::new();
    let (mut league, mut any) = (String::new(), false);
    // the game being read, its day, and what the next text is
    let mut game: Option<(String, Listed, Vec<u32>)> = None;
    let mut next = "";
    let mut done = |g: Option<(String, Listed, Vec<u32>)>| {
        if let Some((day, mut g, score)) = g
            && !day.is_empty()
            && !g.home.is_empty()
            && !g.away.is_empty()
        {
            g.result = g.result.and(score.first().copied().zip(score.get(1).copied()));
            out.push((day, g));
        }
    };
    for t in &toks {
        match t {
            Tok::Open { name, .. } if name == "h3" && league.is_empty() => next = "league",
            Tok::Open { name, attrs, .. } if name == "div" && class(attrs, "match-wrap") => {
                any = true;
                done(game.take());
                let id: String = attrs.split_once("extfix_").map(|(_, r)| r.chars().take_while(char::is_ascii_digit).collect()).unwrap_or_default();
                let result = attrs.contains("STATUS_COMPLETE").then_some((0, 0));
                let g = Listed {
                    id,
                    time: String::new(),
                    home: String::new(),
                    away: String::new(),
                    league: league.clone(),
                    arena: String::new(),
                    result,
                };
                game = (!g.id.is_empty()).then_some((String::new(), g, Vec::new()));
                next = "";
            }
            Tok::Open { name, attrs, .. } if name == "div" && class(attrs, "match-time") => next = "time",
            Tok::Open { name, attrs, .. } if name == "a" && class(attrs, "venuename") => next = "arena",
            Tok::Open { name, attrs, .. } if name == "span" && class(attrs, "team-name-full") => next = "team",
            Tok::Open { name, attrs, .. } if name == "div" && class(attrs, "team-score") => next = "score",
            Tok::Text(s) => {
                if next == "league" {
                    league = s.clone();
                    next = "";
                }
                let Some((day, g, score)) = game.as_mut() else { continue };
                match next {
                    // `Date / Time:` comes before it
                    "time" => {
                        let Some((d, t)) = when(s) else { continue };
                        (*day, g.time) = (d, t);
                    }
                    "arena" => g.arena = s.clone(),
                    "team" if g.home.is_empty() => g.home = s.clone(),
                    "team" if g.away.is_empty() => g.away = s.clone(),
                    "score" => score.extend(s.trim().parse::<u32>()),
                    _ => {}
                }
                next = "";
            }
            _ => {}
        }
    }
    done(game.take());
    any.then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIVE1: &str = include_str!("../tests/feed/genius-live-1.json");
    const LIVE2: &str = include_str!("../tests/feed/genius-live-2.json");
    const FINAL: &str = include_str!("../tests/feed/genius-final.json");
    const SCHEDULE: &str = include_str!("../tests/feed/genius-schedule.html");

    /// Requirements: RP-216.
    #[test]
    fn a_live_game() {
        let (page, roster) = parse_game(LIVE1).unwrap();
        assert_eq!(page.home, Some(Team { name: "Testby Basket".into(), code: "TES".into() }));
        assert_eq!((page.period, page.regular, page.clock.as_deref(), page.final_), (Some(1), 4, Some("06:05"), false));
        let goals: Vec<_> = page
            .events
            .iter()
            .filter_map(|e| {
                if let Kind::Goal { score, points, situation, .. } = &e.kind {
                    Some((*score, *points, situation.as_str(), e.clock.as_str()))
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(goals[..2], [((0, 3), 3, "3P", "00:47"), ((2, 3), 2, "2P", "01:09")]);
        assert_eq!(goals.last().map(|g| g.0), page.score, "the last basket has the score");
        assert_eq!(goals.iter().map(|g| g.1).sum::<u32>(), page.score.map(|(h, a)| h + a).unwrap());
        assert!(page.events.iter().any(|e| matches!(&e.kind, Kind::Foul { player: Some(p), reason } if reason == "personal" && !p.last.is_empty())));
        assert!(page.events.iter().any(|e| matches!(&e.kind, Kind::Goal { assists, .. } if assists.len() == 1)));
        let ids: std::collections::HashSet<_> = page.events.iter().map(|e| &e.id).collect();
        assert_eq!(ids.len(), page.events.len());
        assert_eq!((roster.teams.len(), roster.teams[0].coaches.len(), roster.referees.len()), (2, 2, 3));
        assert!(roster.teams.iter().all(|t| t.players.len() > 8 && t.players.iter().all(|p| p.position == Position::Player)));
    }

    /// Requirements: RP-216. The site turns to the next period in the break: it has not begun before its start is told.
    #[test]
    fn a_break_is_the_end_of_the_period_before_it() {
        let (page, _) = parse_game(LIVE2).unwrap();
        assert_eq!((page.period, page.clock.as_deref()), (Some(1), Some("10:00")));
        let before = parse_game(LIVE1).unwrap().0;
        assert!(diff(&before.events, &page.events).iter().all(|c| matches!(c, Change::New(_))), "an event keeps its id");
    }

    /// Requirements: RP-216.
    #[test]
    fn a_final_game_and_an_overtime() {
        let (page, _) = parse_game(FINAL).unwrap();
        assert_eq!((page.period, page.clock.as_deref(), page.final_), (Some(4), Some("40:00"), true));
        let mut v: Value = serde_json::from_str(FINAL).unwrap();
        let plays = v["pbp"].as_array_mut().unwrap();
        plays.retain(|e| e["actionType"] != "game");
        let mut start = plays.iter().find(|e| e["actionType"] == "period" && e["subType"] == "start").unwrap().clone();
        (start["period"], start["periodType"]) = (1.into(), "OVERTIME".into());
        plays.insert(0, start);
        (v["period"], v["periodType"], v["clock"]) = (1.into(), "OVERTIME".into(), "04:00".into());
        let (page, _) = parse_game(&v.to_string()).unwrap();
        assert_eq!((page.period, page.clock.as_deref(), page.final_), (Some(5), Some("41:00"), false));
        assert_eq!(page.span, Some((2400, 300)), "as the site has it (#870)");
        let length = v.as_object_mut().unwrap().remove("periodLengthOVERTIME");
        assert!(length.is_some());
        assert_eq!(parse_game(&v.to_string()).unwrap().0.span, None, "the overtime's length is not said (#959)");
        v["periodLengthOVERTIME"] = length.unwrap();
        v.as_object_mut().unwrap().remove("periodLengthREGULAR");
        let page = parse_game(&v.to_string()).unwrap().0;
        assert_eq!((page.total, page.span), (true, None), "not made up when the site does not say");
    }

    /// Requirements: RP-216.
    #[test]
    fn the_leagues_list() {
        let all = parse_schedule(SCHEDULE).unwrap();
        let of = |(day, g): &(String, Listed)| format!("{day} {} {} {}-{} {} {} {:?}", g.id, g.time, g.home, g.away, g.league, g.arena, g.result);
        assert_eq!(of(&all[0]), "2026-12-27 8000001 19:04 Testby Basket-BC Provstad Herrar - SBL Herr Testhallen 1 Some((100, 88))");
        assert_eq!(of(&all[1]), "2026-12-29 8000002 19:04 Exempel BBK-Skissby Basket Herrar - SBL Herr Testhallen 2 None");
        assert_eq!(all.len(), 2);
        assert_eq!(parse_schedule("<html><body>Something went wrong</body></html>"), None);
        assert_eq!(when("Jan 5, 2027, 12:30 AM"), Some(("2027-01-05".into(), "00:30".into())));
        assert_eq!(when("Jan 5, 2027, 12:30 PM").unwrap().1, "12:30");
    }

    /// Requirements: RP-216.
    #[test]
    fn not_a_game() {
        for bad in ["", "{}", "[]", "<html></html>", r#"{"tm":{"1":{},"2":{}}}"#] {
            assert_eq!(parse_game(bad), None, "{bad}");
        }
    }
}
