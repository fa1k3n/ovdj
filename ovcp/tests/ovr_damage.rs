//! The sites' pages as nobody should send them (#352, #467: OVR's, Profixio's and Genius Sports'): the real ones with parts taken out, doubled, moved and changed, read by a hub with
//! the scripts that go by OVR. Nothing may panic or take long, and a screen that goes by the events has the match the hub has.
//! To play others: `GAMES=5000 SEED=7 cargo test -p ovdj-engine --test ovr_damage`.
//! Requirements: RP-45, RP-48, RP-216.

use std::collections::BTreeMap;
use std::time::Instant;

use ovcp::core::ClipInfo;
use ovcp::feed::{Page, Roster};
use ovcp::game::Source;
use ovcp::hub::{Hub, Out};
use ovcp::{genius, ovr, profixio};
use serde_json::Value;

const PAGES: [&str; 4] = [
    include_str!("ovr/events-live-1.html"),
    include_str!("ovr/events-live-2.html"),
    include_str!("ovr/events-penalty.html"),
    include_str!("ovr/events-final.html"),
];
const ODD: [&str; 22] = [
    "",
    "<",
    ">",
    "</tr>",
    "<tr>",
    "<td>",
    "<!--",
    "&#x110000;",
    "&",
    "4294967296",
    "99999999999999999999",
    "0",
    "-1",
    "999:59",
    "00:60",
    " - ",
    "(",
    ")",
    "Final Score",
    "Overtime",
    "\u{202e}å🏒",
    "2 min",
];

const PROFIXIO: [&str; 2] = [include_str!("feed/profixio-live.json"), include_str!("feed/profixio-final.json")];
const GENIUS: [&str; 3] = [include_str!("feed/genius-live-1.json"), include_str!("feed/genius-live-2.json"), include_str!("feed/genius-final.json")];

struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n.max(1)
    }
}

/// A place in the text between two letters, more often at a tag's edge or a number.
fn place(d: &mut Dice, s: &str) -> usize {
    let mut i = d.below(s.len() + 1);
    if d.below(3) > 0 {
        i += s.as_bytes()[i..].iter().position(|b| b"<>0123456789".contains(b)).unwrap_or(0);
    }
    while !s.is_char_boundary(i) {
        i += 1;
    }
    i
}

fn damaged(d: &mut Dice, page: &str) -> String {
    let mut s = page.to_string();
    for _ in 0..d.below(6) {
        let (a, b) = (place(d, &s), place(d, &s));
        let (a, b) = (a.min(b), a.max(b));
        // mostly small parts: a page with half of it gone is no page
        let b = if d.below(8) > 0 { (a..=b.min(a + 40)).rev().find(|i| s.is_char_boundary(*i)).unwrap_or(a) } else { b };
        match d.below(4) {
            0 => s.replace_range(a..b, ""),
            1 => s.replace_range(a..b, ODD[d.below(ODD.len())]),
            2 => {
                let part = s[a..b].to_string();
                let at = place(d, &s);
                s.insert_str(at, &part);
            }
            _ => s.insert_str(a, ODD[d.below(ODD.len())]),
        }
    }
    s
}

/// The JSON with some of its values gone, doubled or another: what is no JSON at all says nothing here.
fn damaged_json(d: &mut Dice, v: &mut Value) {
    match v {
        Value::Object(m) if !m.is_empty() => {
            let k = m.keys().nth(d.below(m.len())).unwrap().clone();
            if d.below(12) == 0 {
                m.remove(&k);
            } else {
                damaged_json(d, m.get_mut(&k).unwrap());
            }
        }
        Value::Array(a) if !a.is_empty() => {
            let i = d.below(a.len());
            match d.below(12) {
                0 => drop(a.remove(i)),
                1 => a.push(a[i].clone()),
                2 => a.swap(0, i),
                _ => damaged_json(d, &mut a[i]),
            }
        }
        _ => {
            let odd = ODD[d.below(ODD.len())];
            let big = [-1i64, 0, 1, 2, 3, 5, 99, 4_294_967_296, i64::MAX];
            *v = match d.below(5) {
                0 => Value::Null,
                1 => (d.below(2) == 0).into(),
                2 => odd.into(),
                3 => 1e300.into(),
                _ => big[d.below(big.len())].into(),
            };
        }
    }
}

/// A reading of the game on a site, damaged.
fn reading(d: &mut Dice, site: Source) -> (Option<Page>, Option<Roster>) {
    let mut json = |all: &[&str]| {
        let mut v: Value = serde_json::from_str(all[d.below(all.len())]).unwrap();
        for _ in 0..d.below(40) {
            damaged_json(d, &mut v);
        }
        v.to_string()
    };
    let read = match site {
        Source::Ovr => {
            let one = PAGES[d.below(PAGES.len())];
            let page = damaged(d, one);
            return (ovr::parse_events(&page), ovr::parse_lineup(&damaged(d, include_str!("ovr/lineup.html"))));
        }
        Source::Profixio => {
            let page = json(&PROFIXIO);
            let of = include_str!("feed/profixio-match.html");
            let of = profixio::parse_match(&damaged(d, of)).or_else(|| profixio::parse_match(of)).unwrap();
            profixio::parse_game(&page, &of, 1_798_288_000 + d.below(9_000) as u64)
        }
        Source::Genius => genius::parse_game(&json(&GENIUS)),
    };
    let (page, roster) = read.unzip();
    (page, roster.filter(|r| !r.teams.is_empty()))
}

/// The match as a screen has it from the events.
#[derive(Default)]
struct Screen {
    info: BTreeMap<String, Value>,
    events: BTreeMap<String, Value>,
}

impl Screen {
    fn whole(&mut self, m: &Value) {
        self.info = m.as_object().unwrap().clone().into_iter().collect();
        self.events = m["events"].as_array().into_iter().flatten().map(|e| (e["id"].as_str().unwrap().into(), e.clone())).collect();
    }
    fn take(&mut self, out: &Out) {
        for text in out.lines.iter().map(|l| &l.1).filter(|l| l.starts_with("101 MATCH")) {
            let (name, body) = text.split_once("\r\n").or_else(|| text.split_once('\n')).unwrap_or((text, ""));
            self.event(name, body);
        }
        // an event is two lines
        for w in out.lines.windows(2).filter(|w| w[0].1.starts_with("101 MATCH") && !w[0].1.contains('\n')) {
            self.event(&w[0].1, &w[1].1);
        }
    }
    fn event(&mut self, name: &str, body: &str) {
        let Ok(mut b) = serde_json::from_str::<Value>(body) else { return };
        let o = b.as_object_mut().unwrap();
        o.remove("seq");
        o.remove("rev");
        match name {
            "101 MATCHGAME" => self.whole(&b),
            "101 MATCHINFO" => self.info.extend(b.as_object().unwrap().clone()),
            "101 MATCH" => {
                let id = b["id"].as_str().unwrap().to_string();
                if b["removed"] == true {
                    self.events.remove(&id)
                } else {
                    self.events.insert(id, b)
                };
            }
            _ => {}
        }
    }
}

fn play(seed: u64) -> Result<(), String> {
    let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut core = ovcp::script::standard();
    for c in ["goals/a", "goals/b", "break/a"] {
        core.media.insert(c.into(), ClipInfo { length: 30_000, ..Default::default() });
    }
    let mut h = Hub::new(core, ovcp::automation::Automation::boxed());
    h.game.poller = true;
    let site = Source::ALL[d.below(3)];
    (h.game.gametime, h.game.matchdata) = (Some(site.into()), Some(site));
    h.game.start_on(site);
    let id = h.connect();
    for l in [
        "LOADBG 1-60 goals/a",
        "LOADBG 1-50 goals/b",
        "LOADBG 1-10 break/a",
        "MATCH GAME 1000001",
        r#"AUTOMATION ADD goal-song PARAMS {"home":"1-60","away":"1-50","again":0,"home_players":[{"number":9,"clip":"goals/b"}]}"#,
        r#"AUTOMATION ADD penalty-ends PARAMS {"before":60}"#,
        r#"AUTOMATION ADD one-minute PARAMS {"before":600}"#,
        r#"AUTOMATION ADD intermission-ends PARAMS {"length":60}"#,
        r#"AUTOMATION ADD period-end PARAMS {"to":"1-10"}"#,
    ] {
        let said = h.line(id, l, 0).lines[0].1.clone();
        assert!(said.starts_with("20"), "{l}: {said}");
    }
    let mut screen = Screen::default();
    let state = |h: &mut Hub, now| {
        let l = h.line(id, "MATCH INFO", now).lines;
        serde_json::from_str::<Value>(l.iter().map(|l| l.1.lines().last().unwrap()).next_back().unwrap()).unwrap()
    };
    let _ = h.line(id, "SUBSCRIBE MATCH", 0);
    let m = state(&mut h, 0);
    screen.whole(&m);
    let mut now = 0;
    for step in 0..12 {
        now += 10_000;
        let t = Instant::now();
        let (read, roster) = reading(&mut d, site);
        if let Some(r) = roster {
            h.feed_roster(site, "1000001", r);
        }
        let list = match site {
            Source::Ovr => ovr::parse_games(&damaged(&mut d, include_str!("ovr/games-by-date.html"))),
            Source::Profixio => profixio::parse_games(&damaged(&mut d, include_str!("feed/profixio-games.html"))),
            Source::Genius => {
                genius::parse_schedule(&damaged(&mut d, include_str!("feed/genius-schedule.html"))).map(|l| l.into_iter().map(|g| g.1).collect())
            }
        };
        if let Some(list) = list {
            h.game.listed(site, "2026-12-20", &list, "2026-12-20", "18:00", now);
        }
        screen.take(&h.tick(now));
        match read {
            Some(p) => screen.take(&h.feed_page(site, "1000001", p)),
            None => screen.take(&h.feed_failed(site, "1000001")),
        }
        for _ in 0..4 {
            now += 500;
            screen.take(&h.tick(now));
        }
        if d.below(6) == 0 {
            let l = [
                "MATCH SET PERIOD 2",
                "MATCH SET CLOCK 33:10",
                "MATCH SET SCORE 9 9",
                "MATCH GAMETIME OFF",
                "MATCH GAMETIME OVR",
                "MATCH MATCHDATA OFF",
                "MATCH MATCHDATA OVR",
            ][d.below(7)];
            screen.take(&h.line(id, &l.replace("OVR", site.word()), now));
        }
        if t.elapsed().as_millis() > 1_000 {
            return Err(format!("step {step}: took {} ms", t.elapsed().as_millis()));
        }
        let is = state(&mut h, now);
        for k in ["score", "period", "clock", "left", "final", "home", "away", "penalties"] {
            if screen.info.get(k).unwrap_or(&Value::Null) != &is[k] {
                return Err(format!("step {step}: {k}: a screen has {}, the hub {}", screen.info.get(k).unwrap_or(&Value::Null), is[k]));
            }
        }
        let events: BTreeMap<String, Value> =
            is["events"].as_array().into_iter().flatten().map(|e| (e["id"].as_str().unwrap().into(), e.clone())).collect();
        if h.game.matchdata.is_some() && events != screen.events {
            return Err(format!("step {step}: events: a screen has {:?}, the hub {:?}", screen.events, events));
        }
    }
    let list = h.line(id, "AUTOMATION LIST", now).lines;
    match list.iter().find(|l| l.1.contains("\"error\":\"")) {
        Some(l) => Err(format!("a script failed: {}", l.1)),
        None => Ok(()),
    }
}

#[test]
fn damaged_pages_break_nothing() {
    let number = |name: &str, or: u64| std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (first, games) = (number("SEED", 1), number("GAMES", 60));
    let mut kinds: BTreeMap<String, (u64, String, usize)> = BTreeMap::new();
    for seed in first..first + games {
        let r = std::panic::catch_unwind(|| play(seed)).unwrap_or_else(|p| {
            Err(format!("panic: {}", p.downcast_ref::<String>().cloned().or(p.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()))
        });
        if let Err(e) = r {
            let kind: String = e.chars().filter(|c| !c.is_ascii_digit()).take(30).collect();
            kinds.entry(kind).or_insert((seed, e, 0)).2 += 1;
        }
    }
    let told: Vec<String> =
        kinds.values().map(|(seed, e, n)| format!("{n} times, first game {seed}: {}", e.chars().take(900).collect::<String>())).collect();
    assert!(told.is_empty(), "{}", told.join("\n\n"));
}
