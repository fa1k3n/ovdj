//! The sites read over HTTP (#467), from a server of the test's own with recorded games: invented teams and players.
//! Requirements: RP-44, RP-216.
#![cfg(all(feature = "ovr", feature = "server"))]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use ovcp::automation::Automation;
use ovcp::feed_fetch::{Lists, attach, run, use_base};
use ovcp::handle::Shared;
use ovcp::hub::{Hub, Out};
use ovcp::server::{Net, serve};
use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};

/// Every request that came: its path, and whether it had the mark of what was read before.
type Asked = Arc<Mutex<Vec<(String, bool)>>>;

async fn site(asked: Asked) -> String {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let me = base.clone();
    tokio::spawn(async move {
        while let Ok((mut sock, _)) = l.accept().await {
            let mut req = Vec::new();
            let mut buf = [0; 2048];
            while !req.ends_with(b"\r\n\r\n") {
                match sock.read(&mut buf).await {
                    Ok(n) if n > 0 => req.extend(&buf[..n]),
                    _ => break,
                }
            }
            let req = String::from_utf8_lossy(&req).to_lowercase();
            assert!(req.contains("user-agent: ovdj/"), "no more than the program's name: {req}");
            let path = req.split(' ').nth(1).unwrap_or_default().to_string();
            let marked = req.contains("if-none-match: \"a1\"");
            let before = {
                let mut a = asked.lock().unwrap();
                a.push((path.clone(), marked));
                a.iter().filter(|(p, _)| *p == path).count() - 1
            };
            let (code, body) = match path.split('?').next().unwrap() {
                "/app/lx/match/7000001" => {
                    // the address is in a string of JavaScript, its slashes escaped
                    let (www, own) = ("https://www.profixio.com", me.as_str());
                    let page = include_str!("feed/profixio-match.html");
                    let slashed = |s: &str, by: &str| s.replace('/', by);
                    let mut page = page.replace(www, own);
                    for by in ["\\/", "\\\\/", "\\\\\\/"] {
                        page = page.replace(&slashed(www, by), &slashed(own, by));
                    }
                    (200, page)
                }
                // an address that is too old, once
                "/app/api/emp/7000001/0" if before == 0 => (403, String::new()),
                "/app/api/emp/7000001/0" => (200, include_str!("feed/profixio-live.json").into()),
                "/app/lx/shf" => (200, include_str!("feed/profixio-games.html").into()),
                "/data/8000001/data.json" if marked => (304, String::new()),
                "/data/8000001/data.json" => (200, include_str!("feed/genius-live-1.json").into()),
                "/data/8000002/data.json" => (403, String::new()),
                // refused once in a game
                "/data/8000003/data.json" if before == 1 => (403, String::new()),
                // and at the first reading after a restart in a game (#629)
                "/data/8000004/data.json" if before == 0 => (403, String::new()),
                "/data/8000003/data.json" | "/data/8000004/data.json" => (200, include_str!("feed/genius-live-1.json").into()),
                "/sbf/en/competition/1/schedule" => (200, include_str!("feed/genius-schedule.html").into()),
                "/sbf/en/competition/2/schedule" => (500, String::new()),
                _ => (404, String::new()),
            };
            let head = format!("HTTP/1.1 {code} X\r\nETag: \"a1\"\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", body.len());
            let _ = sock.write_all(head.as_bytes()).await;
            let _ = sock.write_all(body.as_bytes()).await;
            let _ = sock.shutdown().await;
        }
    });
    base
}

fn lists() -> Lists {
    let mut l = Lists::default();
    (l.profixio.club, l.genius.competitions) = (Some(7), vec![2, 1]);
    l
}

fn hub() -> Hub {
    let mut hub = Hub::new(ovcp::script::standard(), Automation::boxed());
    (hub.game.poller, hub.game.lists) = (true, true);
    hub
}

fn engine() -> Shared {
    Shared::new(hub(), Arc::new(|_| {}))
}

/// An engine that follows a game on a site.
fn follows(site: &str, game: &str) -> Shared {
    follows_on(site, game, false)
}

/// `begun`: as after a restart in the game.
fn follows_on(site: &str, game: &str, begun: bool) -> Shared {
    let mut hub = hub();
    let me = hub.connect();
    for l in [format!("MATCH GAMETIME {site}"), format!("MATCH MATCHDATA {site}"), format!("MATCH GAME {game}")] {
        assert!(hub.line(me, &l, 0).lines[0].1.starts_with("202"), "{l}");
    }
    hub.game.begun = begun;
    let s = Shared::new(hub, Arc::new(|_| {}));
    tokio::spawn(run(s.clone(), lists()));
    s
}

async fn ask(s: &Shared, line: &str) -> Value {
    let mut said = String::new();
    s.act(|hub, now| {
        let me = hub.connect();
        said = hub.line(me, line, now).lines.last().unwrap().1.clone();
        Out::default()
    })
    .await;
    serde_json::from_str(said.lines().last().unwrap()).unwrap_or_default()
}

async fn until(s: &Shared, what: impl Fn(&Value) -> bool) -> Value {
    for _ in 0..100 {
        let v = ask(s, "MATCH INFO").await;
        if what(&v) {
            return v;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("not in 10 s: {}", ask(s, "MATCH INFO").await);
}

#[tokio::test]
async fn games_are_followed_on_the_other_sites() {
    let asked = Asked::default();
    use_base(&site(asked.clone()).await);
    let count = |p: &str| asked.lock().unwrap().iter().filter(|(a, _)| a.starts_with(p)).count();
    let hand = follows("PROFIXIO", "7000001");
    let basket = follows("GENIUS", "8000001");
    let refused = follows("GENIUS", "8000003");
    let again = follows_on("GENIUS", "8000004", true);
    let later = follows("GENIUS", "8000002");

    let v = until(&hand, |v| v["connected"] == true).await;
    assert_eq!((&v["score"]["home"], &v["home"]["name"]), (&9.into(), &"IK Testhof".into()));
    assert_eq!(ask(&hand, "MATCH ROSTER").await["home"]["players"].as_array().unwrap().len(), 16);
    assert_eq!((count("/app/lx/match/"), count("/app/api/emp/")), (2, 2), "refused once: the page is read again for a new address");
    let v = until(&basket, |v| v["connected"] == true).await;
    assert_eq!((&v["period"], &v["home"]["code"]), (&1.into(), &"TES".into()));
    // the table has not begun: the names and the start are the list's
    let v = until(&later, |v| v["connected"] == true).await;
    assert_eq!((&v["period"], &v["home"]["name"], &v["events"]), (&0.into(), &"Exempel BBK".into(), &serde_json::json!([])));

    // The day's games, of the club that the setup says.
    let s = engine();
    attach(&s, lists());
    let (tcp, ws) = (tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(), tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap());
    let at = tcp.local_addr().unwrap();
    tokio::spawn(serve(Net::new(s), tcp, ws, None));
    let mut screen = tokio::io::BufReader::new(tokio::net::TcpStream::connect(at).await.unwrap());
    screen.write_all(b"MATCH GAMETIME PROFIXIO\r\nMATCH GAMES 2026-12-26\r\n").await.unwrap();
    let mut said = String::new();
    while !said.contains("Testhallen") {
        let line = tokio::time::timeout(Duration::from_secs(5), screen.read_line(&mut said)).await;
        assert!(line.expect("a list in 5 s").unwrap() > 0, "{said}");
    }
    assert_eq!(said.matches("\"id\":\"700000").count(), 3, "{said}");
    assert_eq!(count("/app/lx/shf?t=matches&from=2026-12-26&to=2026-12-26&club=7"), 1);

    // One league cannot be read: the others' games are listed (#614).
    screen.write_all(b"MATCH GAMETIME GENIUS\r\nMATCH GAMES 2026-12-29\r\n").await.unwrap();
    said.clear();
    while !said.contains("Exempel BBK") {
        let line = tokio::time::timeout(Duration::from_secs(5), screen.read_line(&mut said)).await;
        assert!(line.expect("a list in 5 s").unwrap() > 0 && !said.contains("500 MATCH"), "{said}");
    }

    // The second time what has not changed is not sent again, and the game is as it was.
    tokio::time::sleep(Duration::from_secs(11)).await;
    let data: Vec<bool> = asked.lock().unwrap().iter().filter(|(p, _)| p == "/data/8000001/data.json").map(|a| a.1).collect();
    assert_eq!(data[..2], [false, true]);
    assert_eq!(ask(&basket, "MATCH INFO").await["connected"], true);
    assert_eq!(count("/data/8000003/"), 2);
    let v = ask(&refused, "MATCH INFO").await;
    assert_eq!((&v["period"], v["events"].as_array().unwrap().is_empty()), (&1.into(), false), "a 403 in a game changes nothing (#613)");
    let v = ask(&again, "MATCH INFO").await;
    assert_eq!((count("/data/8000004/"), &v["connected"], &v["period"]), (2, &true.into(), &1.into()));
    assert_eq!(count("/sbf/en/competition/2/"), 2, "nobody looked for the begun games in the lists");
    assert_eq!(count("/app/lx/match/"), 2, "the address is kept");
    assert_eq!(count("/sbf/en/competition/1/"), 2, "and so is the league's list");
}
