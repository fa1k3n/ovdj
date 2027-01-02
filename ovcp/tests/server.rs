//! OVCP over TCP and WebSocket at once, on one hub: a screen on each sees what the other does.

use std::collections::VecDeque;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use ovcp::automation::Automation;
use ovcp::core::{Audio, ClipInfo};
use ovcp::handle::Shared;
use ovcp::hub::Hub;
use ovcp::line::Addr;
use ovcp::server::{Net, serve};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

const WAIT: Duration = Duration::from_secs(5);
/// For what takes its time on a busy computer, in a debug build too (#935): the check of a password, which is slow on purpose.
const SLOW: Duration = Duration::from_secs(60);

struct TcpScreen {
    rd: Lines<BufReader<OwnedReadHalf>>,
    wr: OwnedWriteHalf,
}

/// A connection from 127.0.0.2, which the pairing tests take for another computer.
async fn from_elsewhere(at: SocketAddr) -> TcpStream {
    let sock = tokio::net::TcpSocket::new_v4().unwrap();
    sock.bind(SocketAddr::new(Ipv4Addr::new(127, 0, 0, 2).into(), 0)).unwrap();
    sock.connect(at).await.unwrap()
}

impl TcpScreen {
    async fn new(at: SocketAddr) -> TcpScreen {
        TcpScreen::over(TcpStream::connect(at).await.unwrap())
    }
    fn over(s: TcpStream) -> TcpScreen {
        let (rd, wr) = s.into_split();
        TcpScreen { rd: BufReader::new(rd).lines(), wr }
    }
    async fn send(&mut self, text: &str) {
        self.wr.write_all(text.as_bytes()).await.unwrap();
    }
    async fn next(&mut self) -> String {
        timeout(WAIT, self.rd.next_line()).await.expect("a TCP line in time").unwrap().expect("open")
    }
}

struct WsScreen {
    sock: WebSocketStream<MaybeTlsStream<TcpStream>>,
    got: VecDeque<String>,
}

impl WsScreen {
    async fn new(at: SocketAddr) -> WsScreen {
        let (sock, _) = tokio_tungstenite::connect_async(format!("ws://{at}/ovcp")).await.unwrap();
        WsScreen { sock, got: VecDeque::new() }
    }
    /// From 127.0.0.2, as a browser page of this origin.
    async fn from_elsewhere(at: SocketAddr, origin: Option<&str>) -> Result<WsScreen, String> {
        let mut req = format!("ws://{at}/ovcp").into_client_request().unwrap();
        if let Some(o) = origin {
            req.headers_mut().insert("origin", o.parse().unwrap());
        }
        let stream = MaybeTlsStream::Plain(from_elsewhere(at).await);
        let (sock, _) = tokio_tungstenite::client_async(req, stream).await.map_err(|e| e.to_string())?;
        Ok(WsScreen { sock, got: VecDeque::new() })
    }
    async fn send(&mut self, text: &str) {
        self.sock.send(Message::text(text)).await.unwrap();
    }
    async fn next(&mut self) -> String {
        while self.got.is_empty() {
            let m = timeout(WAIT, self.sock.next()).await.expect("a message in time").expect("open").unwrap();
            if let Message::Text(t) = m {
                assert!(t.ends_with("\r\n"), "a message holds complete lines: {t:?}");
                self.got.extend(t.as_str().split_terminator("\r\n").map(String::from));
            }
        }
        self.got.pop_front().unwrap()
    }
}

/// Requirements: RP-25.
#[tokio::test]
async fn a_screen_on_tcp_and_one_on_websocket_share_the_hub() {
    let mut core = ovcp::script::standard();
    core.media.insert("goals/a".into(), ClipInfo { length: 100_000, title: None, artist: None, art: None, ..Default::default() });
    let played: Arc<Mutex<Vec<Audio>>> = Arc::default();
    let p = played.clone();
    let net = Net::new(Shared::new(Hub::new(core, Automation::boxed()), Arc::new(move |a: &Audio| p.lock().unwrap().push(a.clone()))));
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (tcp_at, ws_at) = (tcp.local_addr().unwrap(), ws.local_addr().unwrap());
    // The screen's files on the WebSocket port.
    let web = std::env::temp_dir().join(format!("ovdj-web-{}", std::process::id()));
    std::fs::create_dir_all(&web).unwrap();
    std::fs::write(web.join("index.html"), "<!DOCTYPE html><title>screen</title>").unwrap();
    tokio::spawn(serve(net, tcp, ws, Some(web.clone())));

    let mut bench = TcpScreen::new(tcp_at).await;
    bench.send("HELLO 0.1 bench\r\nSUBSCRIBE STATE\r\n").await;
    assert_eq!(bench.next().await, "201 HELLO OK");
    bench.next().await;
    assert_eq!(bench.next().await, "201 SUBSCRIBE OK");
    bench.next().await;

    // Two lines in one message.
    let mut tablet = WsScreen::new(ws_at).await;
    tablet.send("HELLO 0.1 tablet\r\nSUBSCRIBE STATE\n").await;
    assert_eq!(tablet.next().await, "201 HELLO OK");
    tablet.next().await;
    assert_eq!(tablet.next().await, "201 SUBSCRIBE OK");
    tablet.next().await;

    // A screen made before the protocol's new name still finds it on /rcp (RP-153).
    let (mut old, _) = tokio_tungstenite::connect_async(format!("ws://{ws_at}/rcp")).await.unwrap();
    old.send(Message::text("PING")).await.unwrap();
    assert!(timeout(WAIT, old.next()).await.unwrap().unwrap().unwrap().into_text().unwrap().contains("PING"));

    // The tablet plays; the bench sees it.
    tablet.send("PLAY 1-60 goals/a").await;
    assert_eq!(tablet.next().await, "202 PLAY OK");
    assert_eq!(tablet.next().await, "101 PLAY");
    assert!(tablet.next().await.contains(r#""clip":"goals/a""#));
    assert_eq!(bench.next().await, "101 PLAY");
    assert!(bench.next().await.contains(r#""layer":"1-60""#));
    // A song played straight away is a change to the session (it would come back cued after a restart).
    for s in [tablet.next().await, bench.next().await] {
        assert_eq!(s, "101 SESSION");
    }
    assert!(tablet.next().await.contains(r#""modified":true"#));
    assert!(bench.next().await.contains(r#""modified":true"#));

    // The bench stops it; the tablet sees it.
    bench.send("STOP 1-60\r\n").await;
    assert_eq!(bench.next().await, "202 STOP OK");
    assert_eq!(bench.next().await, "101 END");
    assert_eq!(tablet.next().await, "101 END");
    assert!(tablet.next().await.contains(r#""reason":"STOPPED""#));
    assert_eq!(tablet.next().await, "101 WAITING", "the stopped song went to Played");
    tablet.next().await;

    let lane = Addr { channel: 1, layer: Some(60) };
    assert_eq!(
        *played.lock().unwrap(),
        [Audio::Start { lane, clip: "goals/a".into(), from: 0, fade_in: 0 }, Audio::Stop { lane, fade: 0 }, Audio::Hush { fade: 0 }]
    );

    // BYE closes the WebSocket.
    tablet.send("BYE").await;
    assert_eq!(tablet.next().await, "202 BYE OK");
    let end = timeout(WAIT, tablet.sock.next()).await.expect("closed in time");
    assert!(matches!(end, None | Some(Ok(Message::Close(_))) | Some(Err(_))), "{end:?}");

    // `/` is the web folder's index.html, next to `/ovcp`.
    let mut http = TcpStream::connect(ws_at).await.unwrap();
    http.write_all(b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").await.unwrap();
    let mut got = String::new();
    timeout(WAIT, tokio::io::AsyncReadExt::read_to_string(&mut http, &mut got)).await.expect("in time").unwrap();
    assert!(got.starts_with("HTTP/1.1 200"), "{got}");
    assert!(got.contains("<title>screen</title>"), "{got}");
    let _ = std::fs::remove_dir_all(&web);
}

/// A kit (#147): a screen on its own network is let in, and asks it to change network; the kit is a stand-in here.
/// Requirements: RP-122, RP-123.
#[cfg(unix)]
#[tokio::test]
async fn a_kit_changes_its_network_and_its_own_wifi_lets_nobody_in() {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};
    let dir = std::env::temp_dir().join(format!("ovdj-kit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let at = dir.join("kit.sock");
    let _ = std::fs::remove_file(&at);
    let kit = tokio::net::UnixListener::bind(&at).unwrap();
    let asked = Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let heard = asked.clone();
    tokio::spawn(async move {
        loop {
            let (sock, _) = kit.accept().await.unwrap();
            let (rd, mut wr) = sock.into_split();
            let mut l = tokio::io::BufReader::new(rd).lines();
            let mut q = Vec::new();
            for _ in 0..3 {
                q.push(l.next_line().await.unwrap().unwrap());
            }
            let q = q.join("|");
            heard.lock().unwrap().push(q.clone());
            let say = match q.as_str() {
                "state||" => "ok\nwifi own\nown OV DJ\npassword abcd2345\naddress 10.42.0.1\ncountry SE\nnew yes\n",
                "scan||" => "ok\n80:WPA2:Norrvik Arena\n\n",
                "own|Rink|password1" => "no common\n",
                "join|Norrvik Arena|wrong1234" => "ok\nno the kit could not join Norrvik Arena\n",
                _ => "no the network is being changed already\n",
            };
            wr.write_all(say.as_bytes()).await.unwrap();
            // As systemd's: what is asked has ended when the socket closes.
            drop(wr);
            let _ = l.into_inner().read(&mut [0]).await;
        }
    });

    let mut hub = Hub::new(ovcp::script::standard(), Automation::boxed());
    let pin = hub.pairing.pin(0).0.unwrap();
    let shared = Shared::new(hub, Arc::new(|_: &Audio| {}));
    let net = Net::new(shared.clone()).with_trusted(|_| false);
    ovcp::kit::attach(&shared, at.clone()).await;
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let tcp_at = tcp.local_addr().unwrap();
    tokio::spawn(serve(net, tcp, ws, None));

    // On the kit's own Wi-Fi too a phone is nobody before it has paired (RP-217): not even the network's password is told.
    let mut phone = TcpScreen::over(from_elsewhere(tcp_at).await);
    phone.send("HELLO 0.1 phone\r\nNETWORK\r\n").await;
    assert_eq!(phone.next().await, "201 HELLO OK");
    assert!(phone.next().await.contains(r#""access":"none""#));
    assert!(phone.next().await.starts_with("503 NETWORK"));
    phone.send(&format!("PAIR {pin} phone\r\n")).await;
    assert_eq!(phone.next().await, "201 PAIR OK");
    phone.next().await;
    // The first is the Admin, whose the network is.
    phone.send("NETWORK\r\n").await;
    assert_eq!(phone.next().await, "201 NETWORK OK");
    let n: serde_json::Value = serde_json::from_str(&phone.next().await).unwrap();
    assert_eq!(
        n,
        serde_json::json!({"wifi": "own", "own": "OV DJ", "venue": null, "password": "abcd2345", "address": "10.42.0.1", "country": "SE", "new": true, "qr": ovcp::qr::rows("WIFI:T:WPA;S:OV DJ;P:abcd2345;;")})
    );
    phone.send("SUBSCRIBE STATE\r\n").await;
    assert_eq!(phone.next().await, "201 SUBSCRIBE OK");
    let state: serde_json::Value = serde_json::from_str(&phone.next().await).unwrap();
    assert_eq!(
        state["network"],
        serde_json::json!({"wifi": "own", "own": "OV DJ", "venue": null, "address": "10.42.0.1", "country": "SE", "new": true, "error": null}),
        "no password"
    );
    phone.send("NETWORK SCAN\r\n").await;
    assert_eq!(phone.next().await, "201 NETWORK OK");
    let found: serde_json::Value = serde_json::from_str(&phone.next().await).unwrap();
    assert_eq!(found, serde_json::json!([{"name": "Norrvik Arena", "needs": "password", "signal": 80}]));
    // It says yes first, and what came of it after.
    phone.send("NETWORK JOIN \"Norrvik Arena\" wrong1234\r\n").await;
    assert_eq!(phone.next().await, "202 NETWORK OK");
    assert_eq!(phone.next().await, "101 NETWORK");
    let on_its_way: serde_json::Value = serde_json::from_str(&phone.next().await).unwrap();
    let is = ["wifi", "venue", "address", "error"].map(|k| on_its_way[k].as_str());
    assert_eq!(is, [Some("venue"), Some("Norrvik Arena"), None, None]);
    assert_eq!(phone.next().await, "101 NETWORK");
    assert!(phone.next().await.contains(r#""error":"could not join Norrvik Arena, so Engine makes its own network again: check the password""#));
    phone.send("NETWORK OWN Rink password1\r\n").await;
    assert_eq!(phone.next().await, "403 NETWORK ERROR one of the first passwords that are guessed: choose another", "RP-226");
    phone.send("NETWORK OWN COUNTRY no\r\n").await;
    assert_eq!(phone.next().await, "503 NETWORK FAILED");
    assert_eq!(asked.lock().unwrap().last().unwrap(), "own NO||", "the country goes with it (#641)");
    phone.send("NETWORK OWN\r\n").await;
    assert_eq!(phone.next().await, "503 NETWORK FAILED");
    assert_eq!(asked.lock().unwrap().last().unwrap(), "own||");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The venue's network goes away by itself: every screen hears it, and why (#657). A screen that comes back asks the kit for nothing.
/// Requirements: RP-223.
#[cfg(unix)]
#[tokio::test]
async fn a_kit_says_when_the_venues_network_is_gone_and_no_screen_that_comes_back_moves_it() {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};
    let dir = tempfile::tempdir().unwrap();
    let (at, told) = (dir.path().join("kit.sock"), dir.path().join("network"));
    let kit = tokio::net::UnixListener::bind(&at).unwrap();
    let on = "wifi venue\nvenue Norrvik Arena\naddress 192.168.7.31\n";
    std::fs::write(&told, on).unwrap();
    let (asked, now) = (Arc::new(std::sync::Mutex::new(Vec::<String>::new())), told.clone());
    let heard = asked.clone();
    tokio::spawn(async move {
        loop {
            let (sock, _) = kit.accept().await.unwrap();
            let (rd, mut wr) = sock.into_split();
            let mut l = tokio::io::BufReader::new(rd).lines();
            let word = l.next_line().await.unwrap().unwrap();
            heard.lock().unwrap().push(word);
            for _ in 0..2 {
                l.next_line().await.unwrap();
            }
            wr.write_all(format!("ok\nown OV DJ\npassword abcd2345\n{}", std::fs::read_to_string(&now).unwrap()).as_bytes()).await.unwrap();
            drop(wr);
            let _ = l.into_inner().read(&mut [0]).await;
        }
    });
    let shared = Shared::new(Hub::new(ovcp::script::standard(), Automation::boxed()), Arc::new(|_: &Audio| {}));
    ovcp::kit::attach_with(&shared, at, dir.path().join("update"), told.clone(), dir.path().join("level")).await;
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let tcp_at = tcp.local_addr().unwrap();
    tokio::spawn(serve(Net::new(shared), tcp, ws, None));

    let mut errors = Vec::new();
    // the same screen, three times over, as a phone that sleeps in between
    for _ in 0..3 {
        let mut phone = TcpScreen::new(tcp_at).await;
        phone.send("HELLO 0.1 phone\r\nSUBSCRIBE STATE\r\nNETWORK\r\n").await;
        loop {
            let l = phone.next().await;
            if l == "201 NETWORK OK" {
                break;
            }
        }
        assert!(phone.next().await.contains("192.168.7.31"));
    }
    assert!(asked.lock().unwrap().iter().all(|q| q == "state"), "{:?}", asked.lock().unwrap());

    let mut phone = TcpScreen::new(tcp_at).await;
    phone.send("HELLO 0.1 phone\r\nSUBSCRIBE STATE\r\n").await;
    for now in ["wifi own\nvenue Norrvik Arena\naddress 10.42.0.1\n", on] {
        std::fs::write(&told, now).unwrap();
        while phone.next().await != "101 NETWORK" {}
        let n: serde_json::Value = serde_json::from_str(&phone.next().await).unwrap();
        errors.push((n["wifi"].clone(), n["error"].clone()));
    }
    assert_eq!(errors[0], ("own".into(), "the network Norrvik Arena is gone, so Engine makes its own".into()));
    assert_eq!(errors[1], ("venue".into(), serde_json::Value::Null), "it is there again");
}

/// The kit is slow to say where it is, and is asked just before and while it joins: no screen hears that it is on its own network until the
/// join has ended (#964), nor does the one who asks.
/// Requirements: RP-122.
#[cfg(unix)]
#[tokio::test]
async fn what_a_kit_said_before_a_join_is_not_told_while_it_joins() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("kit.sock");
    let kit = tokio::net::UnixListener::bind(&at).unwrap();
    let (asked, mut asks) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        loop {
            let (sock, _) = kit.accept().await.unwrap();
            let asked = asked.clone();
            tokio::spawn(async move {
                let (rd, mut wr) = sock.into_split();
                let word = tokio::io::BufReader::new(rd).lines().next_line().await.unwrap().unwrap();
                asked.send(word.clone()).unwrap();
                if word == "join" {
                    wr.write_all(b"ok\n").await.unwrap();
                    tokio::time::sleep(std::time::Duration::from_millis(1500)).await;
                    return wr.write_all(b"no the kit could not join Norrvik Arena\n").await.unwrap();
                }
                tokio::time::sleep(std::time::Duration::from_millis(400)).await;
                wr.write_all(b"ok\nown OV DJ\npassword abcd2345\nwifi own\naddress 10.42.0.1\n").await.unwrap();
            });
        }
    });
    let shared = Shared::new(Hub::new(ovcp::script::standard(), Automation::boxed()), Arc::new(|_: &Audio| {}));
    ovcp::kit::attach_with(&shared, at, dir.path().join("update"), dir.path().join("network"), dir.path().join("level")).await;
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let tcp_at = tcp.local_addr().unwrap();
    tokio::spawn(serve(Net::new(shared), tcp, ws, None));

    let (mut a, mut b) = (TcpScreen::new(tcp_at).await, TcpScreen::new(tcp_at).await);
    b.send("HELLO 0.1 b\r\nSUBSCRIBE STATE\r\n").await;
    while b.next().await != "101 NETWORK" {}
    assert!(b.next().await.contains("10.42.0.1"), "where it is at the start");
    while asks.try_recv().is_ok() {}
    a.send("NETWORK\r\n").await;
    assert_eq!(asks.recv().await.unwrap(), "state"); // on its way when the join begins
    a.send("NETWORK JOIN \"Norrvik Arena\" wrong1234\r\nNETWORK\r\n").await;
    let mut said = Vec::new();
    while said.len() < 2 {
        let l = a.next().await;
        if l == "201 NETWORK OK" {
            said.push(serde_json::from_str::<serde_json::Value>(&a.next().await).unwrap());
        } else {
            assert_eq!(l, "202 NETWORK OK");
        }
    }
    for v in &said {
        assert_eq!(
            (&v["wifi"], &v["venue"], &v["address"], &v["qr"]),
            (&"venue".into(), &"Norrvik Arena".into(), &serde_json::Value::Null, &serde_json::Value::Null)
        );
    }
    let mut heard = Vec::new();
    while heard.len() < 2 {
        while b.next().await != "101 NETWORK" {}
        let v: serde_json::Value = serde_json::from_str(&b.next().await).unwrap();
        heard.push((v["wifi"].clone(), v["error"].as_str().unwrap_or("").to_string()));
    }
    assert_eq!(heard[0], ("venue".into(), String::new()), "on its way");
    assert_eq!(
        heard[1],
        ("own".into(), "could not join Norrvik Arena, so Engine makes its own network again: check the password".into()),
        "and then why not, with nothing in between"
    );
}

/// How loud a box's sound card is: asked of the kit, told to every screen, also when it was changed on the box itself; and nowhere but on a box.
/// Requirements: RP-230.
#[cfg(unix)]
#[tokio::test]
async fn a_boxs_output_level_is_chosen_from_a_screen_and_every_screen_hears_it() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let dir = tempfile::tempdir().unwrap();
    let (at, level) = (dir.path().join("kit.sock"), dir.path().join("level"));
    let kit = tokio::net::UnixListener::bind(&at).unwrap();
    let kept = level.clone();
    tokio::spawn(async move {
        loop {
            let (sock, _) = kit.accept().await.unwrap();
            let (rd, mut wr) = sock.into_split();
            let word = tokio::io::BufReader::new(rd).lines().next_line().await.unwrap().unwrap();
            let say = match word.strip_prefix("level ") {
                Some("line+4") => "no PipeWire is not there\n",
                Some(l) => {
                    std::fs::write(&kept, format!("{l}\n")).unwrap();
                    "ok\n"
                }
                None => "ok\n",
            };
            wr.write_all(say.as_bytes()).await.unwrap();
        }
    });
    let shared = Shared::new(Hub::new(ovcp::script::standard(), Automation::boxed()), Arc::new(|_: &Audio| {}));
    ovcp::kit::attach_with(&shared, at, dir.path().join("update"), dir.path().join("network"), level.clone()).await;
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let tcp_at = tcp.local_addr().unwrap();
    tokio::spawn(serve(Net::new(shared), tcp, ws, None));

    let (mut a, mut b) = (TcpScreen::new(tcp_at).await, TcpScreen::new(tcp_at).await);
    b.send("HELLO 0.1 b\r\nSUBSCRIBE STATE\r\n").await;
    while !b.next().await.contains(r#""outputlevel":{"level":"line-10"}"#) {}
    a.send("OUTPUTLEVEL\r\nOUTPUTLEVEL HEADPHONES\r\nOUTPUTLEVEL LINE+4\r\nOUTPUTLEVEL FULL\r\n").await;
    assert_eq!((a.next().await, a.next().await), ("201 OUTPUTLEVEL OK".into(), r#"{"level":"line-10"}"#.into()));
    // each is answered when it is done, a wrong one at once
    let mut said = [a.next().await, a.next().await, a.next().await];
    said.sort();
    assert_eq!(said[0], "202 OUTPUTLEVEL OK");
    assert!(said[1].starts_with("403 OUTPUTLEVEL ERROR"), "{said:?}");
    assert_eq!(said[2], "500 OUTPUTLEVEL FAILED");
    while b.next().await != "101 OUTPUTLEVEL" {}
    assert!(b.next().await.contains(r#""level":"headphones""#));
    std::fs::write(&level, "mic\n").unwrap();
    while b.next().await != "101 OUTPUTLEVEL" {}
    assert!(b.next().await.contains(r#""level":"mic""#), "changed on the box itself");
}

/// Requirements: RP-122.
#[tokio::test]
async fn a_server_that_is_no_kit_has_no_network_to_change() {
    let (tcp_at, _) = start(Hub::new(ovcp::script::standard(), Automation::boxed()), ovcp::server::IDLE).await;
    let mut s = TcpScreen::new(tcp_at).await;
    s.send("NETWORK\r\nNETWORK JOIN Arena\r\n").await;
    assert_eq!(s.next().await, "501 NETWORK FAILED Engine does not run on a portable kit, so the network is not changed here");
    assert_eq!(s.next().await, "501 NETWORK FAILED Engine does not run on a portable kit, so the network is not changed here");
}

/// A kit says what its update is in a file, and installs it when a screen asks: the server asks the kit's socket.
/// Requirements: RP-197.
#[cfg(unix)]
#[tokio::test]
async fn a_kit_tells_of_its_update_and_installs_it_when_asked() {
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
    let dir = std::env::temp_dir().join(format!("ovdj-kit-update-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (at, told) = (dir.join("kit.sock"), dir.join("update.json"));
    let _ = std::fs::remove_file(&at);
    let kit = tokio::net::UnixListener::bind(&at).unwrap();
    let (asked, mut asks) = tokio::sync::mpsc::unbounded_channel();
    tokio::spawn(async move {
        loop {
            let (sock, _) = kit.accept().await.unwrap();
            let (rd, mut wr) = sock.into_split();
            let word = tokio::io::BufReader::new(rd).lines().next_line().await.unwrap().unwrap();
            wr.write_all(b"ok\n").await.unwrap();
            if word != "state" {
                asked.send(word).unwrap();
            }
        }
    });
    std::fs::write(&told, r#"{"state":"ready","version":"1.1","from":"1.0","running":"1.0"}"#).unwrap();
    let shared = Shared::new(Hub::new(ovcp::script::standard(), Automation::boxed()), Arc::new(|_: &Audio| {}));
    ovcp::kit::attach_with(&shared, at, told.clone(), dir.join("network"), dir.join("level")).await;
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let tcp_at = tcp.local_addr().unwrap();
    tokio::spawn(serve(Net::new(shared), tcp, ws, None));
    let mut s = TcpScreen::new(tcp_at).await;
    let mut said = String::new();
    for _ in 0..50 {
        s.send("UPDATE\r\n").await;
        said = s.next().await;
        if said.starts_with("201") {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    }
    assert_eq!(said, "201 UPDATE OK");
    let v: serde_json::Value = serde_json::from_str(&s.next().await).unwrap();
    assert_eq!((&v["state"], &v["version"], &v["quiet"]), (&"ready".into(), &"1.1".into(), &true.into()));
    s.send("UPDATE INSTALL\r\n").await;
    assert_eq!(s.next().await, "202 UPDATE OK");
    assert_eq!(asks.recv().await.unwrap(), "update-install");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The file that updates a kit is sent to the web port, and goes on to the kit as it comes; only from a screen that may do everything.
/// Requirements: RP-205.
#[cfg(unix)]
#[tokio::test]
async fn an_update_is_sent_to_a_kit_a_piece_at_a_time() {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};
    const SIZE: usize = 40_000_000;
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("kit.sock");
    let kit = tokio::net::UnixListener::bind(&at).unwrap();
    let (asked, mut asks) = tokio::sync::mpsc::unbounded_channel();
    // as `ovdj-kit answer` does it: one that starts with "bad" is refused at once, and one that ends too early is forgotten
    tokio::spawn(async move {
        loop {
            let (sock, _) = kit.accept().await.unwrap();
            let asked = asked.clone();
            tokio::spawn(async move {
                let (rd, mut wr) = sock.into_split();
                let mut rd = tokio::io::BufReader::new(rd);
                let mut word = String::new();
                for _ in 0..3 {
                    let mut l = String::new();
                    rd.read_line(&mut l).await.unwrap();
                    word += &l;
                }
                wr.write_all(b"ok\n").await.unwrap();
                let word = word.trim().to_string();
                if word != "update-take" {
                    if word != "state" {
                        asked.send(word).unwrap();
                    }
                    return;
                }
                let (mut n, mut part) = (0, vec![0; 1 << 16]);
                loop {
                    let got = rd.read(&mut part).await.unwrap();
                    if n == 0 && part.starts_with(b"bad") {
                        wr.write_all(b"no signature\n").await.unwrap();
                        return;
                    }
                    n += got;
                    if got == 0 {
                        break;
                    }
                }
                asked.send(format!("took {n}")).unwrap();
                wr.write_all(if n == SIZE { b"done\n" } else { b"no cut\n" }).await.unwrap_or_default();
            });
        }
    });
    let shared = Shared::new(Hub::new(ovcp::script::standard(), Automation::boxed()), Arc::new(|_: &Audio| {}));
    let net = Net::new(shared.clone()).with_trusted(|ip| ip == IpAddr::V4(Ipv4Addr::LOCALHOST));
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("0.0.0.0:0").await.unwrap();
    let port = ws.local_addr().unwrap().port();
    let tcp_at = tcp.local_addr().unwrap();
    tokio::spawn(serve(net, tcp, ws, None));
    let post = async |from: &str, more: &str, says: usize, body: Vec<u8>| {
        let sock = tokio::net::TcpSocket::new_v4().unwrap();
        sock.bind(format!("{from}:0").parse().unwrap()).unwrap();
        let mut s = sock.connect(format!("127.0.0.1:{port}").parse().unwrap()).await.unwrap();
        let head = format!("POST /update HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\nContent-Length: {says}\r\n{more}\r\n");
        s.write_all(head.as_bytes()).await.unwrap();
        s.write_all(&body).await.unwrap();
        if body.len() < says {
            return String::new();
        }
        let mut all = String::new();
        s.read_to_string(&mut all).await.unwrap();
        format!("{} {}", &all[9..12], all.rsplit("\r\n").next().unwrap())
    };
    let own = "127.0.0.1";
    assert_eq!(post(own, "", 3, b"abc".to_vec()).await, r#"501 {"error":"no kit"}"#);
    ovcp::kit::attach_with(&shared, at, dir.path().join("told.json"), dir.path().join("network"), dir.path().join("level")).await;
    assert_eq!(post("127.0.0.2", "", 3, b"abc".to_vec()).await, r#"403 {"error":"not paired"}"#);
    assert_eq!(post("127.0.0.2", "Authorization: Bearer nonsense\r\n", 3, b"abc".to_vec()).await, r#"403 {"error":"not paired"}"#);
    assert_eq!(post(own, "Origin: https://example.com\r\n", 3, b"abc".to_vec()).await, r#"403 {"error":"origin"}"#);
    // one that looks only, an Admin, and a DJ
    let mut s = TcpScreen::new(tcp_at).await;
    let mut token = Vec::new();
    for (name, only) in [("Board", " READONLY"), ("Desk", ""), ("Tablet", "")] {
        s.send(if name == "Tablet" { "PAIR ROLE DJ\r\n" } else { "PAIR\r\n" }).await;
        assert_eq!(s.next().await, "201 PAIR OK");
        let pin = serde_json::from_str::<serde_json::Value>(&s.next().await).unwrap()["pin"].as_str().unwrap().to_string();
        s.send(&format!("PAIR {pin} \"{name}\"{only}\r\n")).await;
        assert_eq!(s.next().await, "201 PAIR OK");
        token.push(serde_json::from_str::<serde_json::Value>(&s.next().await).unwrap()["token"].as_str().unwrap().to_string());
    }
    let bearer = |n: usize| format!("Authorization: Bearer {}\r\n", token[n]);
    for n in [0, 2] {
        assert_eq!(post("127.0.0.2", &bearer(n), 3, b"abc".to_vec()).await, r#"403 {"error":"not paired"}"#);
    }
    // all of it, and it is installed
    assert_eq!(post("127.0.0.2", &bearer(1), SIZE, vec![b'x'; SIZE]).await, r#"200 {"ok":true}"#);
    assert_eq!(asks.recv().await.unwrap(), format!("took {SIZE}"));
    assert_eq!(asks.recv().await.unwrap(), "update-install");
    // the kit's word for why not, and nothing is installed
    assert_eq!(post(own, "", 100_000, [b"bad".to_vec(), vec![0; 99_997]].concat()).await, r#"400 {"error":"signature"}"#);
    // the screen stops
    post(own, "", SIZE, vec![b'x'; 3_000_000]).await;
    let took = tokio::time::timeout(std::time::Duration::from_secs(10), asks.recv()).await.unwrap().unwrap();
    assert!(took.starts_with("took ") && took != format!("took {SIZE}"), "{took}");
    assert!(asks.try_recv().is_err());
}

/// Pairing over the network: 127.0.0.1 is the server's own machine, 127.0.0.2 another computer.
/// Requirements: RP-29, RP-31.
#[tokio::test]
async fn a_screen_from_another_computer_must_pair_and_a_foreign_page_is_refused() {
    let mut core = ovcp::script::standard();
    core.media.insert("goals/a".into(), ClipInfo { length: 100_000, title: None, artist: None, art: None, ..Default::default() });
    let net =
        Net::new(Shared::new(Hub::new(core, Automation::boxed()), Arc::new(|_: &Audio| {}))).with_trusted(|ip| ip == IpAddr::V4(Ipv4Addr::LOCALHOST));
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (tcp_at, ws_at) = (tcp.local_addr().unwrap(), ws.local_addr().unwrap());
    tokio::spawn(serve(net, tcp, ws, None));

    // The server's own machine: trusted, and it can see the PIN.
    let mut local = TcpScreen::new(tcp_at).await;
    local.send("HELLO 0.1 bench\r\nPAIR\r\n").await;
    assert_eq!(local.next().await, "201 HELLO OK");
    assert!(local.next().await.contains(r#""access":"full""#));
    assert_eq!(local.next().await, "201 PAIR OK");
    let pin: serde_json::Value = serde_json::from_str(&local.next().await).unwrap();
    let pin = pin["pin"].as_str().unwrap().to_string();
    assert_eq!(pin.len(), 6);

    // Another computer over TCP: refused until paired.
    let mut far = TcpScreen::over(from_elsewhere(tcp_at).await);
    far.send("HELLO 0.1 laptop\r\nPLAY 1-60 goals/a\r\nPAIR 000000 laptop\r\n").await;
    assert_eq!(far.next().await, "201 HELLO OK");
    assert!(far.next().await.contains(r#""access":"none""#));
    assert_eq!(far.next().await, "503 PLAY FAILED");
    assert_eq!(far.next().await, if pin == "000000" { "201 PAIR OK" } else { "403 PAIR ERROR the PIN is not right" });

    // A browser on another computer: a page of another web site is refused at the upgrade.
    let e = WsScreen::from_elsewhere(ws_at, Some("https://example.com")).await.err().expect("refused");
    assert!(e.contains("403"), "{e}");
    // The server's own page: it pairs, and then it may play.
    let own = format!("http://{ws_at}");
    let mut tablet = WsScreen::from_elsewhere(ws_at, Some(&own)).await.unwrap();
    tablet.send("PLAY 1-60 goals/a").await;
    assert_eq!(tablet.next().await, "503 PLAY FAILED");
    tablet.send(&format!("PAIR {pin} \"Tablet\"")).await;
    assert_eq!(tablet.next().await, "201 PAIR OK");
    let paired: serde_json::Value = serde_json::from_str(&tablet.next().await).unwrap();
    let token = paired["token"].as_str().unwrap().to_string();
    tablet.send("PLAY 1-60 goals/a").await;
    assert_eq!(tablet.next().await, "202 PLAY OK");

    // Next time it says who it is with the token.
    let mut again = WsScreen::from_elsewhere(ws_at, Some(&own)).await.unwrap();
    again.send(&format!("HELLO 0.1 Tablet TOKEN {token}\r\nSTOP 1-60")).await;
    assert_eq!(again.next().await, "201 HELLO OK");
    assert!(again.next().await.contains(r#""access":"full""#));
    assert_eq!(again.next().await, "202 STOP OK");
    // A wrong token is refused.
    let mut forged = TcpScreen::over(from_elsewhere(tcp_at).await);
    forged.send(&format!("HELLO 0.1 Tablet TOKEN {}\r\n", "0".repeat(64))).await;
    assert_eq!(forged.next().await, "503 HELLO FAILED");
}

/// As a phone does, over the WebSocket: each role pairs, stays connected, and is let in again by its token when its page is loaded anew.
/// Requirements: RP-247.
#[tokio::test]
async fn a_phone_of_each_role_stays_connected_and_comes_back() {
    let net = Net::new(Shared::new(Hub::new(ovcp::script::standard(), Automation::boxed()), Arc::new(|_: &Audio| {})))
        .with_trusted(|ip| ip == IpAddr::V4(Ipv4Addr::LOCALHOST));
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (tcp_at, ws_at) = (tcp.local_addr().unwrap(), ws.local_addr().unwrap());
    tokio::spawn(serve(net, tcp, ws, None));
    let own = format!("http://{ws_at}");
    let mut local = TcpScreen::new(tcp_at).await;
    for (role, pin_for) in [("admin", "PAIR"), ("dj", "PAIR ROLE DJ"), ("volunteer", "PAIR ROLE VOLUNTEER"), ("viewer", "PAIR ROLE VIEWER")] {
        let json = |l: String| serde_json::from_str::<serde_json::Value>(&l).unwrap();
        local.send(&format!("{pin_for}\r\n")).await;
        assert_eq!(local.next().await, "201 PAIR OK");
        let pin = json(local.next().await)["pin"].as_str().unwrap().to_string();
        let mut phone = WsScreen::from_elsewhere(ws_at, Some(&own)).await.unwrap();
        phone.send(&format!("REQ p PAIR {pin} {role}")).await;
        assert_eq!(phone.next().await, "RES p 201 PAIR OK");
        let paired = json(phone.next().await);
        assert_eq!(paired["role"], role);
        let token = paired["token"].as_str().unwrap();
        for page in 0..2 {
            // what the page sends at its start, and then its heartbeat
            phone.send(&format!("HELLO 0.1 {role} TOKEN {token}")).await;
            assert_eq!(phone.next().await, "201 HELLO OK", "{role} {page}");
            assert_eq!(json(phone.next().await)["role"], role);
            for (cmd, reply) in [("SUBSCRIBE", "201"), ("MESSAGES IDS", "202"), ("PING", "")] {
                let req = format!("{page}{}", cmd.len());
                phone.send(&format!("REQ {req} {cmd}")).await;
                let res = format!("RES {req} {reply}");
                while !phone.next().await.starts_with(&res) {}
            }
            if page == 0 {
                phone = WsScreen::from_elsewhere(ws_at, Some(&own)).await.unwrap();
            }
        }
    }
}

/// How long it is to a device and back is measured on both ways in, and forgotten when it goes; the computer's own have none.
/// Requirements: RP-229.
#[tokio::test]
async fn the_way_to_each_device_is_measured() {
    let shared = Shared::new(Hub::new(ovcp::script::standard(), Automation::boxed()), Arc::new(|_: &Audio| {}));
    let net = Net::new(shared.clone()).with_trusted(|ip| ip == IpAddr::V4(Ipv4Addr::LOCALHOST));
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (tcp_at, ws_at) = (tcp.local_addr().unwrap(), ws.local_addr().unwrap());
    let here = net.clone();
    ovcp::vitals::attach(&shared, std::env::temp_dir(), move || here.reached());
    tokio::spawn(serve(net.clone(), tcp, ws, None));

    let mut desk = TcpScreen::over(from_elsewhere(tcp_at).await);
    let mut tablet = WsScreen::from_elsewhere(ws_at, None).await.unwrap();
    desk.send("PING\r\n").await;
    desk.next().await;
    tablet.send("PING").await;
    tablet.next().await;
    let mut bench = TcpScreen::new(tcp_at).await;
    bench.send("HELLO 0.1 bench\r\nSUBSCRIBE HEALTH\r\n").await;
    while bench.next().await != "101 HEALTH" {}
    let first: serde_json::Value = serde_json::from_str(&bench.next().await).unwrap();
    assert!(first["hour"]["memory"][0].as_f64().is_some_and(|m| m > 0.0), "{first}");
    let reached = net.reached();
    assert_eq!(reached.len(), 2, "the bench is on the computer itself");
    if cfg!(target_os = "linux") {
        assert!(reached.iter().all(|l| l.delay.is_some_and(|d| d > 0.0 && d < 1_000.0)));
    }
    drop((desk, tablet));
    for _ in 0..100 {
        if net.reached().is_empty() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("who has gone is still there");
}

/// A server on free ports, closing connections silent for `idle`.
async fn start(hub: Hub, idle: Duration) -> (SocketAddr, SocketAddr) {
    // 127.0.0.1 is the server's own machine, 127.0.0.2 another computer (as in the pairing test).
    let shared = Shared::new(hub, Arc::new(|_: &Audio| {}));
    #[cfg(feature = "ovr")]
    ovcp::feed_fetch::attach(&shared, Default::default());
    let net = Net::new(shared).with_idle(idle).with_trusted(|ip| ip == IpAddr::V4(Ipv4Addr::LOCALHOST));
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = (tcp.local_addr().unwrap(), ws.local_addr().unwrap());
    tokio::spawn(serve(net, tcp, ws, None));
    at
}

/// Requirements: RP-26.
#[tokio::test]
async fn a_silent_connection_is_closed_and_a_pinging_one_stays() {
    let (tcp_at, ws_at) = start(Hub::new(ovcp::script::standard(), Automation::boxed()), Duration::from_millis(400)).await;
    let mut silent = TcpScreen::new(tcp_at).await;
    let mut talking = TcpScreen::new(tcp_at).await;
    let mut ws_silent = WsScreen::new(ws_at).await;
    let mut ws_talking = WsScreen::new(ws_at).await;
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_millis(150)).await;
        talking.send("PING\r\n").await;
        assert_eq!(talking.next().await, "201 PING OK");
        assert_eq!(talking.next().await, "PONG");
        ws_talking.send("PING").await;
        assert_eq!(ws_talking.next().await, "201 PING OK");
        assert_eq!(ws_talking.next().await, "PONG");
    }
    // 1.2 s on: the silent ones were closed after 0.4 s.
    let end = timeout(WAIT, silent.rd.next_line()).await.expect("closed in time");
    assert!(matches!(end, Ok(None) | Err(_)), "{end:?}");
    let end = timeout(WAIT, ws_silent.sock.next()).await.expect("closed in time");
    assert!(matches!(end, None | Some(Ok(Message::Close(_))) | Some(Err(_))), "{end:?}");
}

/// `MATCH GAMES` on a site that never answers: the screen's next command is answered at once.
/// Requirements: RP-27.
#[cfg(feature = "ovr")]
#[tokio::test]
async fn a_slow_lookup_holds_up_nothing() {
    let site = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    ovcp::feed_fetch::use_base(&format!("http://{}", site.local_addr().unwrap()));
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((sock, _)) = site.accept().await {
            held.push(sock); // accepted, never answered
        }
    });
    let mut hub = Hub::new(ovcp::script::standard(), Automation::boxed());
    hub.game.lists = true;
    let (tcp_at, _) = start(hub, Duration::from_secs(15)).await;
    let mut bench = TcpScreen::new(tcp_at).await;
    bench.send("REQ g MATCH GAMES\r\nREQ p PING\r\n").await;
    let first = timeout(Duration::from_secs(1), bench.rd.next_line()).await.expect("the PING answered at once").unwrap();
    assert_eq!(first.as_deref(), Some("RES p 201 PING OK"));
}

/// A screen on another computer that has not paired may PING, and the 15 s rule holds for it as for the others.
/// Requirements: RP-26.
#[tokio::test]
async fn an_unpaired_screen_may_ping_and_a_silent_one_is_closed() {
    let (tcp_at, _) = start(Hub::new(ovcp::script::standard(), Automation::boxed()), Duration::from_millis(400)).await;
    let mut silent = TcpScreen::over(from_elsewhere(tcp_at).await);
    let mut talking = TcpScreen::over(from_elsewhere(tcp_at).await);
    talking.send("HELLO 0.1 phone\r\n").await;
    assert_eq!(talking.next().await, "201 HELLO OK");
    assert!(talking.next().await.contains(r#""access":"none""#));
    for _ in 0..8 {
        tokio::time::sleep(Duration::from_millis(150)).await;
        talking.send("PING\r\n").await;
        assert_eq!(talking.next().await, "201 PING OK");
        assert_eq!(talking.next().await, "PONG");
    }
    let end = timeout(WAIT, silent.rd.next_line()).await.expect("closed in time");
    assert!(matches!(end, Ok(None) | Err(_)), "{end:?}");
}

/// A screen whose connection dropped comes back on a new one, says HELLO with its name and resends a
/// command with the same REQ id: it gets the first reply and the command does not run again.
/// Requirements: RP-22.
#[tokio::test]
async fn a_screen_that_reconnects_and_resends_gets_its_reply_and_the_command_runs_once() {
    let mut core = ovcp::script::standard();
    core.media.insert("goals/a".into(), ClipInfo { length: 100_000, title: None, artist: None, art: None, ..Default::default() });
    let (_, ws_at) = start(Hub::new(core, Automation::boxed()), Duration::from_secs(15)).await;
    let mut bench = WsScreen::new(ws_at).await;
    bench.send("HELLO 0.1 bench").await;
    assert_eq!(bench.next().await, "201 HELLO OK");
    bench.next().await;
    bench.send("REQ r1 LOADBG 1-60 goals/a").await;
    assert_eq!(bench.next().await, "RES r1 202 LOADBG OK");
    drop(bench);
    let mut back = WsScreen::new(ws_at).await;
    back.send("HELLO 0.1 bench").await;
    assert_eq!(back.next().await, "201 HELLO OK");
    back.next().await;
    back.send("REQ r1 LOADBG 1-60 goals/a").await;
    assert_eq!(back.next().await, "RES r1 202 LOADBG OK");
    back.send("INFO 1-60").await;
    assert_eq!(back.next().await, "201 INFO OK");
    let info: serde_json::Value = serde_json::from_str(&back.next().await).unwrap();
    assert_eq!(info["background"]["clip"], "goals/a");
    assert_eq!(info["waiting"], serde_json::json!([]), "the resend did not run again");
}

/// Requirements: RP-128, RP-129. A desk listens on `/sound` with the token it was paired with; not without one, not with a
/// view-only one, and no longer once the server has forgotten it. What it does not take is left out, not kept for later.
#[cfg(feature = "sound")]
#[tokio::test]
async fn a_paired_desk_listens_over_the_network() {
    use ovcp::desks::Desks;
    let mut hub = Hub::new(ovcp::script::standard(), Automation::boxed());
    hub.pairing.pin(0);
    let me = hub.connect_from(true);
    let mut pair = |name: &str| {
        let pin = hub.pairing.pin(0).0.unwrap();
        let out = hub.line(me, &format!("PAIR {pin} {name}"), 0);
        let v: serde_json::Value = serde_json::from_str(&out.lines[1].1).unwrap();
        v["token"].as_str().unwrap().to_string()
    };
    // the second is a Volunteer
    let (full, view, helps) = (pair("laptop"), pair("board READONLY"), pair("phone"));
    let desks: Arc<Desks> = Arc::default();
    let net = Net::new(Shared::new(hub, Arc::new(|_: &Audio| {})))
        .with_trusted(|ip| ip == IpAddr::V4(Ipv4Addr::LOCALHOST))
        .with_desks(desks.clone(), Arc::default());
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("0.0.0.0:0").await.unwrap();
    let (tcp_at, port) = (tcp.local_addr().unwrap(), ws.local_addr().unwrap().port());
    let at = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), port);
    tokio::spawn(serve(net, tcp, ws, None));
    // HELLO says where
    let mut bench = TcpScreen::new(tcp_at).await;
    bench.send("HELLO 0.1 bench\r\n").await;
    bench.next().await;
    assert!(bench.next().await.contains(&format!(r#""sound":{port}"#)));

    let ask = |first: String| async move {
        let req = format!("ws://{at}/sound").into_client_request().unwrap();
        let (mut sock, _) = tokio_tungstenite::client_async(req, from_elsewhere(at).await).await.unwrap();
        sock.send(Message::text(first)).await.unwrap();
        let m = timeout(WAIT, sock.next()).await.unwrap().unwrap().unwrap();
        (sock, m.to_string())
    };
    for bad in ["{}".to_string(), format!(r#"{{"token":"{view}"}}"#), format!(r#"{{"token":"{helps}"}}"#), r#"{"token":"nonsense"}"#.into()] {
        assert_eq!(ask(bad).await.1, r#"{"error":"not paired"}"#);
    }
    assert!(!desks.any());
    let (mut sock, said) = ask(format!(r#"{{"token":"{full}"}}"#)).await;
    assert_eq!(said, r#"{"ok":true}"#);
    // the packets of a stream, 20 ms apart, from the twentieth on: none is answered, so it gets 15 and no more
    let _stream = ovcp::desks::DeskStream::open(desks.clone()).unwrap();
    let mut got = Vec::new();
    while let Ok(Some(Ok(m))) = timeout(Duration::from_millis(300), sock.next()).await {
        let b = m.into_data();
        assert_eq!(b[0], 1);
        got.push(u32::from_le_bytes(b[1..5].try_into().unwrap()));
    }
    assert_eq!(got.len(), 15, "{got:?}");
    // it says what it has: the sound goes on from now, and what was left out does not come
    let mut has = vec![2u8];
    has.extend(got.last().unwrap().to_le_bytes());
    sock.send(Message::binary(has)).await.unwrap();
    let b = timeout(WAIT, sock.next()).await.unwrap().unwrap().unwrap().into_data();
    assert!(u32::from_le_bytes(b[1..5].try_into().unwrap()) > got.last().unwrap() + 10);
    // forgotten: within a second or two it hears nothing more
    bench.send("UNPAIR laptop\r\n").await;
    timeout(WAIT, async { while let Some(Ok(_)) = sock.next().await {} }).await.expect("closed");
    assert!(!desks.any());
}

/// Requirements: RP-130, RP-131. A desk talks to the arena on `/sound`: only a Volunteer or more, one at a time, and
/// the music comes back when it lets go, falls silent, is gone, or is forgotten.
#[cfg(feature = "sound")]
#[tokio::test]
async fn a_paired_desk_talks_to_the_arena() {
    use ovdj_link::{kind, message, parse};
    type Sock = WebSocketStream<TcpStream>;
    let mut hub = Hub::new(ovcp::script::standard(), Automation::boxed());
    let me = hub.connect_from(true);
    let mut pair = |name: &str| {
        let pin = hub.pairing.pin(0).0.unwrap();
        let out = hub.line(me, &format!("PAIR {pin} {name}"), 0);
        serde_json::from_str::<serde_json::Value>(&out.lines[1].1).unwrap()["token"].as_str().unwrap().to_string()
    };
    // the last is a Volunteer
    let (full, view, other) = (pair("laptop"), pair("board READONLY"), pair("tablet"));
    let mic: Arc<ovcp::mic::Mic> = Arc::default();
    let net = Net::new(Shared::new(hub, Arc::new(|_: &Audio| {})))
        .with_trusted(|ip| ip == IpAddr::V4(Ipv4Addr::LOCALHOST))
        .with_desks(Arc::default(), mic.clone());
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("0.0.0.0:0").await.unwrap();
    let (tcp_at, port) = (tcp.local_addr().unwrap(), ws.local_addr().unwrap().port());
    let at = SocketAddr::new(Ipv4Addr::LOCALHOST.into(), port);
    tokio::spawn(serve(net, tcp, ws, None));

    async fn next(s: &mut Sock) -> Message {
        timeout(WAIT, s.next()).await.expect("in time").expect("open").unwrap()
    }
    let ask = |token: String| async move {
        let req = format!("ws://{at}/sound").into_client_request().unwrap();
        let (mut sock, _) = tokio_tungstenite::client_async(req, from_elsewhere(at).await).await.unwrap();
        sock.send(Message::text(format!(r#"{{"token":"{token}","name":"liar","voice":true}}"#))).await.unwrap();
        let m = next(&mut sock).await;
        (sock, m.to_string())
    };
    assert_eq!(ask(view).await.1, r#"{"error":"not paired"}"#);
    assert_eq!(ask("nonsense".into()).await.1, r#"{"error":"not paired"}"#);
    let (mut desk, ok) = ask(full.clone()).await;
    assert_eq!(ok, r#"{"ok":true}"#);
    let (mut tablet, _) = ask(other).await;

    let mut bench = TcpScreen::new(tcp_at).await;
    /// How the server is: who talks, and the music's level.
    async fn now(bench: &mut TcpScreen) -> (serde_json::Value, f64) {
        bench.send("INFO\r\n").await;
        assert_eq!(bench.next().await, "201 INFO OK");
        let v: serde_json::Value = serde_json::from_str(&bench.next().await).unwrap();
        (v["talking"]["screen"].clone(), v["channels"]["1"]["duck"].as_f64().unwrap())
    }
    async fn back(bench: &mut TcpScreen) {
        timeout(WAIT, async { while now(bench).await != (serde_json::Value::Null, 1.0) {} }).await.expect("the music back");
    }
    let mut enc = opusic_c::Encoder::new(opusic_c::Channels::Mono, opusic_c::SampleRate::Hz48000, opusic_c::Application::LowDelay).unwrap();
    // 1 is the first after a press
    let mut piece = |n: u32| {
        if n == 1 {
            enc.reset().unwrap();
        }
        let pcm: Vec<f32> = (0..480).map(|i| ((n * 480 + i) as f32 * 440.0 / 48_000.0 * std::f32::consts::TAU).sin() * 0.5).collect();
        let mut opus = [0u8; 1500];
        let len = enc.encode_float_to_slice(&pcm, &mut opus).unwrap();
        Message::binary(message(kind::VOICE, n, &opus[..len]))
    };

    // nothing is heard before it may talk
    assert!(mic.wanted());
    let mouth = Arc::default();
    mic.open(&mouth, Arc::default(), 1.0);
    desk.send(piece(0)).await.unwrap();
    desk.send(Message::text(r#"{"talk":true,"duck":0.3}"#)).await.unwrap();
    assert_eq!(next(&mut desk).await.to_string(), r#"{"talk":true}"#);
    assert_eq!(now(&mut bench).await, ("laptop".into(), 0.3), "by the name it was paired with");
    assert_eq!(mic.late(), Some(Duration::ZERO));
    // someone else has to wait
    tablet.send(Message::text(r#"{"talk":true}"#)).await.unwrap();
    let said: serde_json::Value = serde_json::from_str(&next(&mut tablet).await.to_string()).unwrap();
    assert_eq!(said, serde_json::json!({"talk": false, "by": "laptop"}));
    // each packet is heard, also in place of one that is lost, and answered with how late it is
    for n in [1, 2, 4] {
        desk.send(piece(n)).await.unwrap();
        let b = next(&mut desk).await.into_data();
        let (k, of, late) = parse(&b).unwrap();
        assert_eq!((k, of), (kind::HEARD, n));
        assert_eq!(u32::from_le_bytes(late.try_into().unwrap()), if n == 4 { 40_000 } else { n * 10_000 });
    }
    let mut out = [[0f32; 2]; 960];
    mouth.fill(48_000.0, &mut out);
    let loud = |x: &[[f32; 2]]| x.iter().fold(0f32, |m, x| m.max(x[0]));
    assert!(loud(&out[480..]) > 0.3, "it is the voice: {:?}", out.chunks(120).map(loud).collect::<Vec<_>>());
    // let go
    desk.send(Message::text(r#"{"talk":false}"#)).await.unwrap();
    back(&mut bench).await;
    // silent for 300 ms: over, and it is told
    desk.send(Message::text(r#"{"talk":true}"#)).await.unwrap();
    assert_eq!(next(&mut desk).await.to_string(), r#"{"talk":true}"#);
    assert_eq!(next(&mut desk).await.to_string(), r#"{"talk":false}"#);
    back(&mut bench).await;
    // gone in the middle of a word: the other can talk
    desk.send(Message::text(r#"{"talk":true}"#)).await.unwrap();
    assert_eq!(next(&mut desk).await.to_string(), r#"{"talk":true}"#);
    drop(desk);
    back(&mut bench).await;
    tablet.send(Message::text(r#"{"talk":true}"#)).await.unwrap();
    assert_eq!(next(&mut tablet).await.to_string(), r#"{"talk":true}"#);
    // forgotten while it talks
    bench.send("UNPAIR tablet\r\n").await;
    assert_eq!(bench.next().await, "202 UNPAIR OK");
    let mut n = 10;
    timeout(WAIT, async {
        while tablet.send(piece(n)).await.is_ok() {
            n += 1;
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("closed");
    back(&mut bench).await;
}

/// A screen paired with the hub, for everything: its token.
fn token(hub: &mut Hub, name: &str) -> String {
    let (me, pin) = (hub.connect(), hub.pairing.pin(0).0.unwrap());
    let out = hub.line(me, &format!("PAIR {pin} {name}"), 0);
    let v: serde_json::Value = serde_json::from_str(&out.lines[1].1).unwrap();
    v["token"].as_str().unwrap().to_string()
}

/// Every way in, tried from another computer that has not paired (#589; the list is docs/decisions/0014): each refuses it, whatever it
/// sends, but for what pairing itself needs. A way in that is added gets a line here.
/// Requirements: RP-26, RP-205, RP-217.
#[cfg(all(unix, feature = "sound"))]
#[tokio::test]
async fn whoever_has_not_paired_is_refused_on_every_way_in() {
    let hub = Hub::new(ovcp::script::standard(), Automation::boxed());
    let shared = Shared::new(hub, Arc::new(|a: &Audio| panic!("a sound for nobody: {a:?}")));
    let net = Net::new(shared).with_trusted(|_| false).with_desks(Arc::default(), Arc::default());
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (tcp_at, ws_at) = (tcp.local_addr().unwrap(), ws.local_addr().unwrap());
    let web = tempfile::tempdir().unwrap();
    std::fs::write(web.path().join("index.html"), "the page that asks for the PIN").unwrap();
    tokio::spawn(serve(net, tcp, ws, Some(web.path().into())));

    let wants = [
        "INFO",
        "CLS",
        "STATUS",
        "CHECK",
        "NETWORK",
        "NETWORK SCAN",
        "NETWORK OWN \"Mine\" abcd1234",
        "UPDATE",
        "UPDATE INSTALL",
        "PAIR",
        "PAIRED",
        "UNPAIR x",
        "ADMIN x ON",
        "SUBSCRIBE STATE",
        "PLAY 1-60 goals/a",
        "STOP 1-60",
        "MATCH INFO",
        "MATCH ROSTER",
        "MATCH SET SCORE 9 9",
        "MIXER 1 MASTERVOLUME 0",
        "PLAYLOG",
        "SESSION LIST",
        "GAMETYPE GET",
        "AUTOMATION LIST",
    ];
    let mut screen = TcpScreen::over(from_elsewhere(tcp_at).await);
    let req = format!("ws://{ws_at}/ovcp").into_client_request().unwrap();
    let (mut page, _) = tokio_tungstenite::client_async(req, from_elsewhere(ws_at).await).await.unwrap();
    for line in wants {
        screen.send(&format!("{line}\r\n")).await;
        let said = screen.next().await;
        assert!(said.starts_with("503 "), "TCP, {line}: {said}");
        page.send(Message::text(line)).await.unwrap();
        let said = timeout(WAIT, page.next()).await.unwrap().unwrap().unwrap().to_string();
        assert!(said.starts_with("503 "), "WebSocket, {line}: {said}");
    }
    // the path of old, and with a token that is not one
    let req = format!("ws://{ws_at}/rcp").into_client_request().unwrap();
    let (mut old, _) = tokio_tungstenite::client_async(req, from_elsewhere(ws_at).await).await.unwrap();
    old.send(Message::text(format!("HELLO 0.1 phone TOKEN {}", "0".repeat(64)))).await.unwrap();
    old.send(Message::text("STOP 1-60")).await.unwrap();
    let mut said = String::new();
    while !said.contains("STOP") {
        said = timeout(WAIT, old.next()).await.unwrap().unwrap().unwrap().to_string();
        assert!(!said.contains(r#""access":"full""#), "{said}");
    }
    assert!(said.starts_with("503 "), "{said}");

    for first in ["{}", r#"{"voice":true}"#, r#"{"token":"nonsense"}"#] {
        let req = format!("ws://{ws_at}/sound").into_client_request().unwrap();
        let (mut sock, _) = tokio_tungstenite::client_async(req, from_elsewhere(ws_at).await).await.unwrap();
        sock.send(Message::text(first)).await.unwrap();
        assert_eq!(timeout(WAIT, sock.next()).await.unwrap().unwrap().unwrap().to_string(), r#"{"error":"not paired"}"#, "/sound, {first}");
    }

    let http = |head: &str, body: &str| {
        let ask = format!("{head} HTTP/1.1\r\nHost: {ws_at}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}", body.len());
        async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};
            let mut sock = from_elsewhere(ws_at).await;
            sock.write_all(ask.as_bytes()).await.unwrap();
            let mut said = String::new();
            timeout(WAIT, sock.read_to_string(&mut said)).await.unwrap().unwrap();
            said
        }
    };
    let said = http("POST /update", "an update").await;
    assert!(said.starts_with("HTTP/1.1 403") && said.contains("not paired"), "{said}");
    // The page's own files are for everybody, as it is the page that asks for the PIN: nothing of the arena's is in them, and nothing else is there.
    assert!(http("GET /", "").await.contains("the page that asks for the PIN"));
    for path in ["/../default.toml", "/%2e%2e/default.toml", "/ovcp-state.json", "/log"] {
        assert!(http(&format!("GET {path}"), "").await.starts_with("HTTP/1.1 4"), "{path}");
    }
}

/// Requirements: RP-129, RP-130, RP-217. A paired desk listens and talks, and goes on doing so; one on the same network without a token does not.
#[cfg(feature = "sound")]
#[tokio::test]
async fn a_paired_desk_listens_and_talks_and_its_neighbour_does_not() {
    let desks: Arc<ovcp::desks::Desks> = Arc::default();
    let mut hub = Hub::new(ovcp::script::standard(), Automation::boxed());
    let token = token(&mut hub, "laptop");
    let net = Net::new(Shared::new(hub, Arc::new(|_: &Audio| {}))).with_trusted(|_| false).with_desks(desks.clone(), Arc::default());
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = ws.local_addr().unwrap();
    tokio::spawn(serve(net, tcp, ws, None));
    let ask = |from: [u8; 4], first: String| async move {
        let sock = tokio::net::TcpSocket::new_v4().unwrap();
        sock.bind(SocketAddr::new(Ipv4Addr::from(from).into(), 0)).unwrap();
        let req = format!("ws://{at}/sound").into_client_request().unwrap();
        let (mut sock, _) = tokio_tungstenite::client_async(req, sock.connect(at).await.unwrap()).await.unwrap();
        sock.send(Message::text(first)).await.unwrap();
        let m = timeout(WAIT, sock.next()).await.unwrap().unwrap().unwrap();
        (sock, m.to_string())
    };
    let voice = format!(r#"{{"voice":true,"name":"laptop","token":"{token}"}}"#);
    assert_eq!(ask([127, 0, 0, 9], "{}".into()).await.1, r#"{"error":"not paired"}"#);
    let (mut sock, said) = ask([127, 0, 0, 2], format!(r#"{{"token":"{token}"}}"#)).await;
    assert_eq!(said, r#"{"ok":true}"#);
    assert_eq!(ask([127, 0, 0, 9], r#"{"voice":true}"#.into()).await.1, r#"{"error":"not paired"}"#);
    let (mut desk, said) = ask([127, 0, 0, 2], voice).await;
    assert_eq!(said, r#"{"ok":true}"#);
    desk.send(Message::text(r#"{"talk":true}"#)).await.unwrap();
    assert_eq!(timeout(WAIT, desk.next()).await.unwrap().unwrap().unwrap().to_string(), r#"{"talk":true}"#);
    // it is looked at again every second
    assert!(timeout(Duration::from_millis(2300), sock.next()).await.is_err(), "still there");
    assert!(desks.any());
}

/// The log is on the disk, read back over the wire while the server goes on, and after it has started again.
/// Requirements: RP-139, RP-141.
#[tokio::test]
async fn the_play_log_is_on_the_disk_and_exported_over_the_wire() {
    let dir = tempfile::tempdir().unwrap();
    let hub = || {
        let mut core = ovcp::script::standard();
        core.media.insert("goals/a".into(), ClipInfo { length: 100_000, title: Some("Engine".into()), ..Default::default() });
        let (store, _) = ovcp::disk::DiskStore::open(dir.path()).unwrap();
        Hub::new(core, Automation::boxed()).with_store(Box::new(store))
    };
    let (at, _) = start(hub(), ovcp::server::IDLE).await;
    let mut s = TcpScreen::new(at).await;
    s.send("PLAY 1-60 goals/a\r\nSTOP 1-60\r\nPLAYLOG VERIFY\r\n").await;
    assert_eq!(s.next().await, "202 PLAY OK");
    assert_eq!(s.next().await, "202 STOP OK");
    assert_eq!(s.next().await, "201 PLAYLOG OK");
    let v: serde_json::Value = serde_json::from_str(&s.next().await).unwrap();
    assert_eq!((&v["ok"], &v["entries"]), (&true.into(), &2.into()));
    let raw = std::fs::read_to_string(dir.path().join(ovcp::disk::LOG_FILE)).unwrap();
    assert!(raw.lines().count() == 2 && raw.contains("Engine"), "{raw}");
    // Changed on the disk: told, and by the next server too.
    std::fs::write(dir.path().join(ovcp::disk::LOG_FILE), raw.replace("Engine", "Motor")).unwrap();
    let (at, _) = start(hub(), ovcp::server::IDLE).await;
    let mut s = TcpScreen::new(at).await;
    s.send("PLAYLOG EXPORT AS JSON\r\n").await;
    assert_eq!(s.next().await, "201 PLAYLOG OK");
    let v: serde_json::Value = serde_json::from_str(&s.next().await).unwrap();
    assert_eq!((&v["ok"], &v["plays"]), (&false.into(), &1.into()));
}

/// Whether the engine has closed this one, reading what is still on its way.
async fn closed(s: &mut TcpScreen) -> bool {
    timeout(WAIT, async { while let Ok(Some(_)) = s.rd.next_line().await {} }).await.is_ok()
}

/// #358. Requirements: RP-169.
#[tokio::test]
async fn too_many_connections_are_turned_away_and_the_others_go_on() {
    let (tcp_at, ws_at) = start(Hub::new(ovcp::script::standard(), Automation::boxed()), Duration::from_secs(60)).await;
    let mut desk = TcpScreen::new(tcp_at).await;
    let ping = async |s: &mut TcpScreen| {
        s.send("PING\r\n").await;
        assert_eq!(s.next().await, "201 PING OK");
        assert_eq!(s.next().await, "PONG");
    };
    ping(&mut desk).await;
    // One other computer has 64, on all ports together.
    let mut far = Vec::new();
    for n in 0..64 {
        far.push(TcpScreen::over(from_elsewhere(if n % 2 == 0 { tcp_at } else { ws_at }).await));
    }
    let mut more = TcpScreen::over(from_elsewhere(tcp_at).await);
    assert!(closed(&mut more).await);
    assert!(WsScreen::from_elsewhere(ws_at, None).await.is_err());
    // The server's own machine has its own places: 256, and one is taken.
    let mut near = Vec::new();
    for _ in 0..255 {
        near.push(TcpScreen::new(tcp_at).await);
    }
    ping(near.last_mut().unwrap()).await;
    let mut more = TcpScreen::new(tcp_at).await;
    assert!(closed(&mut more).await);
    ping(&mut desk).await;
    // When some have gone there is room again.
    near.truncate(200);
    far.truncate(10);
    tokio::time::sleep(Duration::from_millis(300)).await;
    ping(&mut TcpScreen::new(tcp_at).await).await;
    ping(&mut TcpScreen::over(from_elsewhere(tcp_at).await)).await;
    assert!(WsScreen::from_elsewhere(ws_at, None).await.is_ok());
}

/// How much comes before the engine closes this one; None: it is open still.
async fn rest(c: &mut TcpStream) -> Option<usize> {
    timeout(WAIT, async {
        let (mut all, mut b) = (0, vec![0; 64 << 10]);
        while let Ok(n @ 1..) = c.read(&mut b).await {
            all += n;
        }
        all
    })
    .await
    .ok()
}

/// #864. Requirements: RP-26, RP-169.
#[tokio::test]
async fn the_web_port_closes_what_is_silent_and_gives_the_place_to_another() {
    let (_, at) = start(Hub::new(ovcp::script::standard(), Automation::boxed()), Duration::from_millis(600)).await;
    // nothing at all, half a request, one that comes a letter at a time, and one that asked once and is silent after the answer
    let mut all = Vec::new();
    for n in 0..64 {
        let mut c = from_elsewhere(at).await;
        let sends: &[u8] = [&b""[..], b"GET / HTTP/1.1\r\n", b"G", b"GET /nothing HTTP/1.1\r\nHost: x\r\n\r\n"][n % 4];
        c.write_all(sends).await.unwrap();
        all.push(c);
    }
    assert!(WsScreen::from_elsewhere(at, None).await.is_err(), "no room");
    let (mut slow, began) = (all.remove(2), tokio::time::Instant::now());
    let drip = tokio::spawn(async move {
        while slow.write_all(b"E").await.is_ok() && began.elapsed() < WAIT {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        began.elapsed()
    });
    for (n, c) in all.iter_mut().enumerate() {
        assert!(rest(c).await.is_some(), "{n} is open still");
    }
    assert!(drip.await.unwrap() < WAIT, "a letter at a time is no request");
    assert!(WsScreen::from_elsewhere(at, None).await.is_ok(), "there is room again");
}

/// #864. Requirements: RP-169.
#[tokio::test]
async fn a_file_that_nobody_takes_is_not_kept_waiting_and_a_slow_one_gets_it_all() {
    const SIZE: usize = 24 << 20;
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("big"), vec![b'x'; SIZE]).unwrap();
    let idle = Duration::from_millis(600);
    let net = Net::new(Shared::new(Hub::new(ovcp::script::standard(), Automation::boxed()), Arc::new(|_: &Audio| {}))).with_idle(idle);
    let (tcp, ws) = (tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(), tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap());
    let at = ws.local_addr().unwrap();
    tokio::spawn(serve(net, tcp, ws, Some(dir.path().to_path_buf())));
    let ask = async || {
        // little room of its own, so that what is not read waits at the engine
        let sock = tokio::net::TcpSocket::new_v4().unwrap();
        sock.set_recv_buffer_size(16 << 10).unwrap();
        let mut c = sock.connect(at).await.unwrap();
        c.write_all(b"GET /big HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").await.unwrap();
        c
    };
    let (mut none, mut slow) = (ask().await, ask().await);
    // A little at a time for longer than the limit, as on a weak Wi-Fi: so little that there is no room for more at the engine all that
    // while. Then the rest.
    let (mut got, mut b, began) = (0, vec![0; 64 << 10], tokio::time::Instant::now());
    while got < SIZE {
        let n = timeout(WAIT, slow.read(&mut b)).await.unwrap().unwrap();
        assert!(n > 0, "closed after {got} bytes");
        got += n;
        if began.elapsed() < idle * 4 {
            tokio::time::sleep(idle / 10).await;
        }
    }
    assert!(began.elapsed() > idle * 3);
    // the other one's time is over by now, also where the system does not say how much is left
    tokio::time::sleep(idle * 2).await;
    let n = rest(&mut none).await.expect("open still");
    assert!(n < SIZE, "it was all sent to one that took nothing");
}

/// #359. Requirements: RP-169.
#[tokio::test]
async fn a_line_that_is_too_long_is_refused_and_its_connection_closed() {
    let (tcp_at, ws_at) = start(Hub::new(ovcp::script::standard(), Automation::boxed()), Duration::from_secs(60)).await;
    // Not let in yet: 64 kB.
    let mut far = TcpScreen::over(from_elsewhere(tcp_at).await);
    let _ = far.wr.write_all(&vec![b'A'; 100_000]).await;
    assert_eq!(far.next().await, "400 ERROR");
    assert_eq!(far.next().await, "A".repeat(60));
    assert!(closed(&mut far).await);
    let mut far = WsScreen::from_elsewhere(ws_at, None).await.unwrap();
    far.send(&"A".repeat(100_000)).await;
    assert_eq!(far.next().await, "400 ERROR");
    assert_eq!(far.next().await, "A".repeat(60));
    // Let in: as long as a big venue's list, and not without an end.
    let mut desk = TcpScreen::new(tcp_at).await;
    desk.send(&format!("PLAY 1-60 {}\r\nPING\r\n", "a".repeat(5_000_000))).await;
    let said = desk.next().await;
    assert!(said.starts_with("404 PLAY ERROR aaaa") && said.len() < 200, "{} long", said.len());
    assert_eq!(desk.next().await, "201 PING OK");
    desk.next().await;
    let _ = desk.wr.write_all(&vec![b'A'; 17 << 20]).await;
    assert_eq!(desk.next().await, "400 ERROR");
    desk.next().await;
    assert!(closed(&mut desk).await);
}

/// #360. Requirements: RP-169.
#[tokio::test]
async fn one_that_does_not_read_is_closed_and_the_others_go_on() {
    let (tcp_at, ws_at) = start(Hub::new(ovcp::script::standard(), Automation::boxed()), Duration::from_millis(1500)).await;
    // It asks and asks: its commands wait, and then it is closed.
    let mut asks = TcpStream::connect(tcp_at).await.unwrap();
    let gone = async {
        while asks.write_all("INFO\r\n".repeat(20_000).as_bytes()).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    };
    timeout(Duration::from_secs(20), gone).await.expect("the one that asks is closed");
    // It only listens, with a WebSocket, and still says that it is there. It never reads the socket.
    let sock = tokio::net::TcpSocket::new_v4().unwrap();
    sock.set_recv_buffer_size(4096).unwrap();
    let sock = MaybeTlsStream::Plain(sock.connect(ws_at).await.unwrap());
    let (mut deaf, _) = tokio_tungstenite::client_async(format!("ws://{ws_at}/ovcp"), sock).await.unwrap();
    let mut desk = TcpScreen::new(tcp_at).await;
    desk.send("INFO\r\n").await;
    desk.next().await;
    let state = desk.next().await.len();
    // It is behind by 5 MB from the start, so that it takes fewer events.
    deaf.send(Message::text(format!("SUBSCRIBE STATE\n{}", "INFO\n".repeat((5 << 20) / state)))).await.unwrap();
    let gone = async {
        for n in 0.. {
            let many: String = (0..200).map(|i| format!("LANE SET 1-60 NAME \"{n} {i} {}\"\r\n", "x".repeat(40))).collect();
            desk.send(&many).await;
            for _ in 0..200 {
                assert_eq!(desk.next().await, "202 LANE OK");
            }
            if deaf.send(Message::text("PING")).await.is_err() {
                return;
            }
        }
    };
    timeout(Duration::from_secs(60), gone).await.expect("the deaf one is closed");
}

/// One that reads slowly, but reads, gets every reply. Requirements: RP-169.
#[tokio::test]
async fn one_that_asks_much_and_reads_gets_it_all() {
    let (tcp_at, _) = start(Hub::new(ovcp::script::standard(), Automation::boxed()), Duration::from_secs(5)).await;
    let TcpScreen { mut rd, mut wr } = TcpScreen::new(tcp_at).await;
    let n = 5000;
    tokio::spawn(async move {
        wr.write_all("INFO\r\n".repeat(n).as_bytes()).await.unwrap();
        std::future::pending::<()>().await;
        drop(wr);
    });
    tokio::time::sleep(Duration::from_millis(500)).await;
    for _ in 0..n {
        assert_eq!(timeout(WAIT, rd.next_line()).await.unwrap().unwrap().unwrap(), "201 INFO OK");
        timeout(WAIT, rd.next_line()).await.unwrap().unwrap().unwrap();
    }
}

/// #361. Requirements: RP-170.
#[tokio::test]
async fn a_line_that_is_not_utf_8_is_refused_and_the_connection_stays() {
    let (tcp_at, _) = start(Hub::new(ovcp::script::standard(), Automation::boxed()), Duration::from_secs(60)).await;
    let mut s = TcpScreen::new(tcp_at).await;
    s.wr.write_all(b"PLAY 1-60 m\xe5l\r\nREQ 7 PLAY 1-60 m\xe5l\r\nPING\r\n").await.unwrap();
    assert_eq!(s.next().await, "400 ERROR");
    assert_eq!(s.next().await, "PLAY 1-60 m\u{fffd}l");
    assert_eq!(s.next().await, "RES 7 400 ERROR");
    assert_eq!(s.next().await, "PLAY 1-60 m\u{fffd}l");
    assert_eq!(s.next().await, "201 PING OK");
}

// ---------- a box's encrypted ways in (#664) ----------

/// What went over a network, both ways, as somebody there would record it; and what the device sent, alone.
#[derive(Clone, Default)]
struct Recorded(Arc<Mutex<(Vec<u8>, Vec<u8>)>>);

impl Recorded {
    fn has(&self, what: &str) -> bool {
        self.0.lock().unwrap().0.windows(what.len()).any(|w| w == what.as_bytes())
    }
    fn sent(&self) -> Vec<u8> {
        self.0.lock().unwrap().1.clone()
    }
    /// A way to `to` for one device, 127.0.0.2, where all is recorded.
    async fn way(&self, to: SocketAddr) -> SocketAddr {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (at, me) = (l.local_addr().unwrap(), self.clone());
        tokio::spawn(async move {
            let (near, far) = (l.accept().await.unwrap().0, from_elsewhere(to).await);
            let ((mut nr, mut nw), (mut fr, mut fw)) = (near.into_split(), far.into_split());
            let other = me.clone();
            tokio::spawn(async move {
                let mut part = [0; 4096];
                while let Ok(n @ 1..) = fr.read(&mut part).await {
                    other.0.lock().unwrap().0.extend(&part[..n]);
                    if nw.write_all(&part[..n]).await.is_err() {
                        break;
                    }
                }
                let _ = nw.shutdown().await;
            });
            let mut part = [0; 4096];
            while let Ok(n @ 1..) = nr.read(&mut part).await {
                {
                    let mut r = me.0.lock().unwrap();
                    r.0.extend(&part[..n]);
                    r.1.extend(&part[..n]);
                }
                if fw.write_all(&part[..n]).await.is_err() {
                    break;
                }
            }
            let _ = fw.shutdown().await;
        });
        at
    }
}

/// As a phone whose user goes on past the browser's warning: any certificate will do.
#[derive(Debug)]
struct Any(rustls::crypto::CryptoProvider);

impl rustls::client::danger::ServerCertVerifier for Any {
    fn verify_server_cert(
        &self,
        _: &rustls::pki_types::CertificateDer<'_>,
        _: &[rustls::pki_types::CertificateDer<'_>],
        _: &rustls::pki_types::ServerName<'_>,
        _: &[u8],
        _: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        Ok(rustls::client::danger::ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        m: &[u8],
        c: &rustls::pki_types::CertificateDer<'_>,
        d: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls12_signature(m, c, d, &self.0.signature_verification_algorithms)
    }
    fn verify_tls13_signature(
        &self,
        m: &[u8],
        c: &rustls::pki_types::CertificateDer<'_>,
        d: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(m, c, d, &self.0.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.0.signature_verification_algorithms.supported_schemes()
    }
}

type Tls = tokio_rustls::client::TlsStream<TcpStream>;

async fn encrypted(sock: TcpStream) -> Tls {
    #[allow(deprecated)]
    let provider = rustls::crypto::ring::default_provider();
    let config = rustls::ClientConfig::builder_with_provider(Arc::new(provider.clone()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(Any(provider)))
        .with_no_client_auth();
    let name = rustls::pki_types::ServerName::try_from("ovdj.local").unwrap();
    timeout(WAIT, tokio_rustls::TlsConnector::from(Arc::new(config)).connect(name, sock)).await.expect("in time").expect("encrypted")
}

/// Sends lines, and reads until one that `until` is in; or the end.
async fn tell(s: &mut (impl tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin), lines: &str, until: &str) -> String {
    s.write_all(lines.as_bytes()).await.unwrap();
    s.flush().await.unwrap();
    let (mut all, mut part) = (String::new(), [0; 4096]);
    while !all.contains(until) {
        match timeout(if lines.contains("PASSWORD") { SLOW } else { WAIT }, s.read(&mut part)).await.expect("an answer in time") {
            Ok(n @ 1..) => all.push_str(&String::from_utf8_lossy(&part[..n])),
            _ => break,
        }
    }
    all
}

fn token_in(said: &str) -> String {
    said.split("\"token\":\"").nth(1).expect(said).split('"').next().unwrap().into()
}

struct Box_ {
    /// OVCP and the web, in plain text and encrypted. On 127.0.0.1 it is on the venue's network, on 127.0.0.9 on its own Wi-Fi.
    plain: (u16, u16),
    secure: (u16, u16),
    plays: Arc<Mutex<usize>>,
    shared: Shared,
    _data: tempfile::TempDir,
}

/// A box: 127.0.0.1 is itself, 127.0.0.2 a device.
async fn a_box() -> Box_ {
    a_box_that_waits(ovcp::server::IDLE).await
}

/// One that closes connections silent for `idle`.
async fn a_box_that_waits(idle: Duration) -> Box_ {
    let data = tempfile::tempdir().unwrap();
    std::fs::write(data.path().join("index.html"), "OV DJ Web").unwrap();
    let mut core = ovcp::script::standard();
    core.media.insert("goals/a".into(), ClipInfo { length: 100_000, ..Default::default() });
    let plays = Arc::new(Mutex::new(0));
    let count = plays.clone();
    let pairing = ovcp::pair::Pairing::fixed().by_way();
    let shared = Shared::new(
        Hub::new(core, Automation::boxed()).with_pairing(pairing),
        Arc::new(move |a: &Audio| *count.lock().unwrap() += usize::from(format!("{a:?}").starts_with("Start"))),
    );
    let own = ovcp::secure::Own { address: Ipv4Addr::new(127, 0, 0, 9), bits: 8 };
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    let identity = ovcp::secure::Identity::open(data.path(), &["ovdj".into()], Some(own), now).unwrap();
    let net = Net::new(shared.clone()).with_trusted(|ip| ip == IpAddr::V4(Ipv4Addr::LOCALHOST)).with_secure(identity, Some(own)).with_idle(idle);
    let mut ports = Vec::new();
    for _ in 0..4 {
        ports.push(tokio::net::TcpListener::bind("0.0.0.0:0").await.unwrap());
    }
    let n: Vec<u16> = ports.iter().map(|p| p.local_addr().unwrap().port()).collect();
    let mut p = ports.into_iter();
    let mut next = || p.next().unwrap();
    let (tcp, ws, secure) = (next(), next(), (next(), next()));
    tokio::spawn(ovcp::server::serve_secure(net, tcp, ws, Some(secure), Some(data.path().into()), axum::Router::new()));
    Box_ { plain: (n[0], n[1]), secure: (n[2], n[3]), plays, shared, _data: data }
}

const VENUE: Ipv4Addr = Ipv4Addr::LOCALHOST;
const OWN: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 9);

impl Box_ {
    /// The PIN now, from the box itself.
    async fn pin(&self) -> String {
        let mut here = TcpStream::connect((VENUE, self.plain.0)).await.unwrap();
        let said = tell(&mut here, "PAIR\r\n", "\"seconds\"").await;
        said.split("\"pin\":\"").nth(1).expect(&said)[..6].into()
    }
}

/// #864. Requirements: RP-26.
#[tokio::test]
async fn the_encrypted_web_port_closes_what_is_silent_too() {
    let b = a_box_that_waits(Duration::from_millis(600)).await;
    let at = SocketAddr::from((VENUE, b.secure.1));
    let mut all = Vec::new();
    for sends in [&b""[..], b"GET / HTTP/1.1\r\n", b"GET / HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"] {
        let mut c = encrypted(from_elsewhere(at).await).await;
        c.write_all(sends).await.unwrap();
        c.flush().await.unwrap();
        all.push((c, sends.ends_with(b"\r\n\r\n")));
    }
    for (mut c, whole) in all {
        let (mut said, mut b) = (Vec::new(), [0; 4096]);
        while let Ok(n @ 1..) = timeout(WAIT, c.read(&mut b)).await.expect("open still") {
            said.extend_from_slice(&b[..n]);
        }
        assert_eq!(String::from_utf8_lossy(&said).ends_with("OV DJ Web"), whole);
    }
}

/// On a venue's network a token, a PIN and an update never go in plain text: all of it is recorded and looked through. On the box's own Wi-Fi
/// the same record has them, so it would be seen.
/// Requirements: RP-232.
#[tokio::test]
async fn on_a_venues_network_no_token_pin_or_update_can_be_read() {
    let b = a_box().await;
    let recorded = Recorded::default();

    // OV DJ Desktop
    let mut desk = encrypted(TcpStream::connect(recorded.way((VENUE, b.secure.0).into()).await).await.unwrap()).await;
    let hello = tell(&mut desk, "HELLO 0.1 desk\r\n", "}").await;
    assert!(
        hello.contains(r#""access":"none""#) && hello.contains(&format!(r#""secure":{{"ovcp":{},"web":{}}}"#, b.secure.0, b.secure.1)),
        "{hello}"
    );
    let first = b.pin().await;
    let token = token_in(&tell(&mut desk, &format!("PAIR {first} \"Desk\"\r\n"), "\"token\"").await);
    let hello = tell(&mut desk, &format!("HELLO 0.1 Desk TOKEN {token}\r\n"), "}").await;
    assert!(hello.contains(r#""access":"full""#), "{hello}");
    // its update
    let mut web = encrypted(TcpStream::connect(recorded.way((VENUE, b.secure.1).into()).await).await.unwrap()).await;
    let update = "THE-UPDATE-FILE".repeat(100);
    let post =
        format!("POST /update HTTP/1.1\r\nHost: ovdj.local\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{update}", update.len());
    // Windows is never a box, and has no such path: there only that it cannot be read on the way
    let said = tell(&mut web, &post, if cfg!(unix) { "}" } else { "\r\n\r\n" }).await;
    assert!(!cfg!(unix) || said.contains("no kit"), "let in, though this is no kit: {said}");

    // a phone: the page, and its WebSocket
    let mut page = encrypted(TcpStream::connect(recorded.way((VENUE, b.secure.1).into()).await).await.unwrap()).await;
    assert!(tell(&mut page, "GET / HTTP/1.1\r\nHost: ovdj.local\r\n\r\n", "OV DJ Web").await.contains("200 OK"));
    let sock = encrypted(TcpStream::connect(recorded.way((VENUE, b.secure.1).into()).await).await.unwrap()).await;
    let mut req = "wss://127.0.0.1/ovcp".into_client_request().unwrap();
    req.headers_mut().insert("origin", "https://127.0.0.1".parse().unwrap());
    let (mut phone, _) = tokio_tungstenite::client_async(req, sock).await.unwrap();
    let second = b.pin().await;
    phone.send(Message::Text(format!("PAIR {second} \"Phone\"").into())).await.unwrap();
    let said = timeout(WAIT, phone.next()).await.unwrap().unwrap().unwrap().into_text().unwrap();
    let phones = token_in(&said);

    for secret in [&first, &second, &token, &phones, "THE-UPDATE-FILE", "TOKEN", "PAIR", "ovcp"] {
        assert!(!recorded.has(secret), "{secret} was sent in plain text");
    }

    // the same on its own Wi-Fi, in plain text: this test would see it
    let (own, pin) = (Recorded::default(), b.pin().await);
    let mut old = TcpStream::connect(own.way((OWN, b.plain.0).into()).await).await.unwrap();
    let plain = token_in(&tell(&mut old, &format!("PAIR {pin} \"Old\"\r\n"), "\"token\"").await);
    assert!(own.has(&pin) && own.has(&plain));

    // a token opens only the kind of way it was given on
    let mut desk = encrypted(from_elsewhere((VENUE, b.secure.0).into()).await).await;
    assert!(tell(&mut desk, &format!("HELLO 0.1 Old TOKEN {plain}\r\n"), "\n").await.contains("503 HELLO FAILED"));
    let mut near = from_elsewhere((OWN, b.plain.0).into()).await;
    assert!(tell(&mut near, &format!("HELLO 0.1 Desk TOKEN {token}\r\n"), "\n").await.contains("503 HELLO FAILED"));
    let mut near = from_elsewhere((OWN, b.plain.0).into()).await;
    assert!(tell(&mut near, &format!("HELLO 0.1 Old TOKEN {plain}\r\n"), "}").await.contains(r#""access":"full""#));
}

/// Without encryption a venue's network gets nothing: OVCP is closed before a word, and the web has only a page that leads to the other one.
/// Requirements: RP-232.
#[tokio::test]
async fn in_plain_text_a_venues_network_gets_only_the_way_to_the_other_page() {
    let b = a_box().await;
    let mut desk = from_elsewhere((VENUE, b.plain.0).into()).await;
    let _ = desk.write_all(b"HELLO 0.1 desk\r\n").await;
    let mut got = Vec::new();
    let _ = timeout(WAIT, desk.read_to_end(&mut got)).await.expect("closed in time");
    assert!(got.is_empty(), "{}", String::from_utf8_lossy(&got));
    // the encrypted port says so too, to a browser that comes without
    for port in [b.plain.1, b.secure.1] {
        // at once, by the address it came to, and only for now: the name is good in plain text on the box's own Wi-Fi (#835)
        for host in ["ovdj.local", "evil.example"] {
            let mut s = from_elsewhere((VENUE, port).into()).await;
            let said = tell(&mut s, &format!("GET /?x=1 HTTP/1.1\r\nHost: {host}\r\n\r\n"), "\r\n\r\n").await;
            assert!(said.starts_with("HTTP/1.1 307") && said.contains("no-store") && said.contains("x-ovdj-only-encrypted"), "{said}");
            assert!(said.contains(&format!("location: https://{VENUE}:{}/\r\n", b.secure.1)), "{said}");
        }
        for (what, code) in [("POST /", "403"), ("GET /ovcp", "403"), ("GET /sound", "403"), ("POST /update", "403"), ("GET /index.html", "403")] {
            let mut s = from_elsewhere((VENUE, port).into()).await;
            let said = tell(&mut s, &format!("{what} HTTP/1.1\r\nHost: ovdj.local\r\nContent-Length: 0\r\n\r\n"), "</html>").await;
            assert!(said.starts_with(&format!("HTTP/1.1 {code}")) && said.contains("x-ovdj-only-encrypted"), "{what} on {port}: {said}");
            assert!(said.contains(&format!("https://{VENUE}:{}/", b.secure.1)) && !said.contains("OV DJ Web"), "{said}");
        }
    }
    // its own Wi-Fi and the box itself, as before
    for mut s in [from_elsewhere((OWN, b.plain.1).into()).await, TcpStream::connect((VENUE, b.plain.1)).await.unwrap()] {
        assert!(tell(&mut s, "GET / HTTP/1.1\r\nHost: ovdj.local\r\n\r\n", "OV DJ Web").await.contains("200 OK"));
    }
}

/// A phone that is on the venue's network opens a pairing link that is in plain text (#764): whoever listens there has the code, so it lets
/// nobody in any more, and the page says why. On the box's own Wi-Fi, and encrypted, it is as it was.
/// Requirements: RP-233.
#[tokio::test]
async fn a_pairing_link_opened_in_plain_text_on_a_venues_network_is_good_no_more() {
    let b = a_box().await;
    b.shared.act(|hub, now| hub.network(serde_json::json!({"wifi": "own", "own": "OV DJ"}), now)).await;
    let link = async || {
        let mut here = TcpStream::connect((VENUE, b.plain.0)).await.unwrap();
        let said = tell(&mut here, "PAIR LINK\r\n", "\"url\"").await;
        said.split("\"code\":\"").nth(1).expect(&said)[..16].to_string()
    };
    for (at, port, spoiled) in [(VENUE, b.plain.1, true), (VENUE, b.secure.1, true), (OWN, b.plain.1, false)] {
        for capitals in [true, false] {
            let code = link().await;
            let path = if capitals { format!("/P/{code}") } else { format!("/p/{}", code.to_lowercase()) };
            let mut phone = from_elsewhere((at, port).into()).await;
            let said = tell(&mut phone, &format!("GET {path} HTTP/1.1\r\nHost: ovdj.local\r\nConnection: close\r\n\r\n"), "</html>").await;
            assert_eq!((said.contains("The QR code no longer works"), said.contains(&format!("/#pair={code}"))), (spoiled, !spoiled), "{said}");
            let mut other = encrypted(from_elsewhere((VENUE, b.secure.0).into()).await).await;
            let said = tell(&mut other, &format!("PAIR {code} \"Listener\"\r\n"), "\r\n").await;
            assert!(said.starts_with(if spoiled { "403 PAIR ERROR" } else { "201 PAIR OK" }), "{path} on {at}:{port}: {said}");
        }
    }
    let code = link().await;
    let mut phone = from_elsewhere((VENUE, b.plain.1).into()).await;
    tell(&mut phone, "GET /P/0000000000000000 HTTP/1.1\r\nHost: ovdj.local\r\n\r\n", "</html>").await;
    let mut phone = encrypted(from_elsewhere((VENUE, b.secure.0).into()).await).await;
    assert!(tell(&mut phone, &format!("PAIR {code} \"Phone\"\r\n"), "\r\n").await.starts_with("201"), "nobody spoils another's");
}

/// On the venue's Wi-Fi the QR code's link has the box's address there, as phones are slow to find a name (#835).
/// Requirements: RP-233.
#[tokio::test]
async fn a_pairing_link_on_a_venues_network_has_the_boxs_address() {
    let b = a_box().await;
    for (wifi, address, at) in [
        ("venue", Some("192.168.7.31"), "HTTPS://192.168.7.31"),
        ("venue", None, "HTTPS://OVDJ.LOCAL"),
        ("venue", Some("x/y"), "HTTPS://OVDJ.LOCAL"),
        ("own", Some("10.42.0.1"), "HTTP://OVDJ.LOCAL"),
    ] {
        b.shared.act(move |hub, now| hub.network(serde_json::json!({"wifi": wifi, "address": address}), now)).await;
        let mut here = TcpStream::connect((VENUE, b.plain.0)).await.unwrap();
        let said = tell(&mut here, "PAIR LINK\r\n", "}").await;
        assert!(said.contains(&format!("\"url\":\"{at}/P/")), "{said}");
    }
}

/// What was recorded is sent again, and nothing happens. And one that never agrees on the encryption holds nobody up.
/// Requirements: RP-232.
#[tokio::test]
async fn what_was_recorded_and_is_sent_again_does_nothing() {
    let b = a_box().await;
    let at = SocketAddr::from((VENUE, b.secure.0));
    let _slow = from_elsewhere(at).await;
    let recorded = Recorded::default();
    let mut desk = encrypted(TcpStream::connect(recorded.way(at).await).await.unwrap()).await;
    let pin = b.pin().await;
    tell(&mut desk, &format!("PAIR {pin} \"Desk\"\r\n"), "\"token\"").await;
    assert!(tell(&mut desk, "PLAY 1-60 goals/a\r\n", "\n").await.contains("202 PLAY OK"));
    assert_eq!(*b.plays.lock().unwrap(), 1);
    drop(desk);
    let again = recorded.sent();
    assert!(again.len() > 300, "all of it was recorded");
    for _ in 0..3 {
        let mut s = from_elsewhere(at).await;
        let _ = s.write_all(&again).await;
        let _ = timeout(WAIT, s.read_to_end(&mut Vec::new())).await.expect("closed in time");
    }
    assert_eq!(*b.plays.lock().unwrap(), 1);
}

/// A pairing link (#764) on a box: a paired device makes it, its address sends a phone to the page with the code after `#`, and the code lets
/// one phone in, without a PIN. The Wi-Fi's code comes with the password, and is as secret.
/// Requirements: RP-233.
#[cfg(unix)]
#[tokio::test]
async fn a_link_lets_one_phone_in_and_the_wifi_has_a_code_too() {
    use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};
    let dir = tempfile::tempdir().unwrap();
    let at = dir.path().join("kit.sock");
    let kit = tokio::net::UnixListener::bind(&at).unwrap();
    let venue = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let on_venue = venue.clone();
    tokio::spawn(async move {
        loop {
            let (sock, _) = kit.accept().await.unwrap();
            let (rd, mut wr) = sock.into_split();
            let mut l = tokio::io::BufReader::new(rd).lines();
            for _ in 0..3 {
                l.next_line().await.unwrap();
            }
            let wifi = if on_venue.load(std::sync::atomic::Ordering::Relaxed) { "venue\nvenue Norrvik Arena" } else { "own" };
            let say = format!("ok\nwifi {wifi}\nown OV DJ\npassword abcd2345\naddress 10.42.0.1\n");
            let _ = wr.write_all(say.as_bytes()).await;
            drop(wr);
            let _ = l.into_inner().read(&mut [0]).await;
        }
    });
    let web = dir.path().join("web");
    std::fs::create_dir(&web).unwrap();
    std::fs::write(web.join("index.html"), "the page").unwrap();
    let mut hub = Hub::new(ovcp::script::standard(), Automation::boxed());
    let pin = hub.pairing.pin(0).0.unwrap();
    let shared = Shared::new(hub, Arc::new(|_: &Audio| {}));
    let net = Net::new(shared.clone()).with_trusted(|_| false);
    ovcp::kit::attach_with(&shared, at, dir.path().join("u"), dir.path().join("n"), dir.path().join("l")).await;
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (tcp_at, ws_at) = (tcp.local_addr().unwrap(), ws.local_addr().unwrap());
    tokio::spawn(serve(net, tcp, ws, Some(web)));
    let json = |s: String| serde_json::from_str::<serde_json::Value>(&s).unwrap();

    let mut laptop = TcpScreen::over(from_elsewhere(tcp_at).await);
    laptop.send(&format!("PAIR {pin} Laptop\r\nSUBSCRIBE STATE\r\nPAIR LINK\r\n")).await;
    assert_eq!(laptop.next().await, "201 PAIR OK");
    laptop.next().await;
    assert_eq!(laptop.next().await, "201 SUBSCRIBE OK");
    assert!(json(laptop.next().await)["network"].get("qr").is_none(), "the state never has it");
    let link = loop {
        // the kit may say which network it is on in between
        match laptop.next().await.as_str() {
            "201 PAIR OK" => break json(laptop.next().await),
            _ => _ = laptop.next().await,
        }
    };
    let code = link["code"].as_str().unwrap().to_string();
    assert_eq!(link["url"], format!("HTTP://OVDJ.LOCAL/P/{code}"));
    assert_eq!((&link["seconds"], &link["readonly"]), (&300.into(), &false.into()));
    assert_eq!(link["qr"].as_array().unwrap().len(), 25);

    // what the phone's camera opens
    let get = |path: String| async move {
        let mut sock = from_elsewhere(ws_at).await;
        sock.write_all(format!("GET {path} HTTP/1.1\r\nHost: {ws_at}\r\nConnection: close\r\n\r\n").as_bytes()).await.unwrap();
        let mut said = String::new();
        timeout(WAIT, sock.read_to_string(&mut said)).await.unwrap().unwrap();
        said
    };
    for path in [format!("/P/{code}"), format!("/p/{}", code.to_lowercase())] {
        let said = get(path).await;
        assert!(said.starts_with("HTTP/1.1 303") && said.contains(&format!("location: /#pair={code}\r\n")) && said.contains("no-store"), "{said}");
    }
    assert!(get("/p/https:%2F%2Fexample.org".into()).await.contains("location: /\r\n"), "it leads nowhere else");

    let mut phone = TcpScreen::over(from_elsewhere(tcp_at).await);
    phone.send(&format!("PAIR LINK\r\nPAIR {code} iPhone\r\nMATCH INFO\r\n")).await;
    assert!(phone.next().await.starts_with("503 PAIR"), "one that is not in makes no links");
    assert_eq!(phone.next().await, "201 PAIR OK");
    let said = json(phone.next().await);
    assert_eq!((&said["name"], &said["readonly"], &said["by"]), (&"iPhone".into(), &false.into(), &"Laptop".into()));
    assert_eq!(phone.next().await, "201 MATCH OK");
    while laptop.next().await != "101 PAIRED" {}
    let heard = json(laptop.next().await);
    assert_eq!((&heard["name"], &heard["by"]), (&"iPhone".into(), &"Laptop".into()));
    assert!(heard.get("token").is_none());

    let mut second = TcpScreen::over(from_elsewhere(tcp_at).await);
    second.send(&format!("MESSAGES TEXT\r\nPAIR {code} Android\r\n")).await;
    second.next().await;
    assert!(second.next().await.starts_with("403 PAIR ERROR the QR code has been used"));

    laptop.send("NETWORK\r\n").await;
    while laptop.next().await != "201 NETWORK OK" {}
    assert!(json(laptop.next().await)["qr"].as_array().unwrap().len() >= 25);
    venue.store(true, std::sync::atomic::Ordering::Relaxed);
    laptop.send("NETWORK\r\n").await;
    while laptop.next().await != "201 NETWORK OK" {}
    assert!(json(laptop.next().await)["qr"].is_null(), "the venue's Wi-Fi is not the box's to give away");
}

/// The engine's password lets OV DJ Desktop in over its own encrypted port, and nobody else; on the way it cannot be read, and what is kept of it
/// is not the password.
/// Requirements: RP-239.
#[tokio::test]
async fn the_password_lets_a_desktop_in_by_its_own_port_alone() {
    // it says nothing while it waits for an answer, which the apps never do: not closed for that before the answer is there
    let b = a_box_that_waits(SLOW).await;
    let recorded = Recorded::default();
    let mut here = TcpStream::connect((VENUE, b.plain.0)).await.unwrap();
    assert!(tell(&mut here, "PASSWORD \"rink kiosk 88\"\r\n", "\n").await.contains("202 PASSWORD OK"));
    let kept = std::fs::read_dir(b._data.path()).unwrap().filter_map(|f| std::fs::read(f.unwrap().path()).ok());
    assert!(kept.into_iter().all(|f| !f.windows(5).any(|w| w == b"kiosk")));

    let mut desk = encrypted(TcpStream::connect(recorded.way((VENUE, b.secure.0).into()).await).await.unwrap()).await;
    assert!(tell(&mut desk, "HELLO 0.1 Desk\r\n", "}").await.contains(r#""password":true"#));
    assert!(tell(&mut desk, "PAIR PASSWORD \"rink kiosk 89\" Desk\r\n", "\n").await.contains("403 PAIR ERROR"));
    let said = tell(&mut desk, "PAIR PASSWORD \"rink kiosk 88\" Desk\r\n", "\"token\"").await;
    assert!(said.contains(r#""left":null"#), "kept: {said}");
    assert!(tell(&mut desk, "INFO\r\n", "\n").await.contains("201 INFO OK"));
    assert!(!recorded.has("kiosk"));

    // the page's encrypted port, and plain text on the box's own Wi-Fi
    let sock = encrypted(from_elsewhere((VENUE, b.secure.1).into()).await).await;
    let mut req = "wss://127.0.0.1/ovcp".into_client_request().unwrap();
    req.headers_mut().insert("origin", "https://127.0.0.1".parse().unwrap());
    let (mut page, _) = tokio_tungstenite::client_async(req, sock).await.unwrap();
    page.send(Message::Text("PAIR PASSWORD \"rink kiosk 88\" Phone".into())).await.unwrap();
    let said = timeout(SLOW, page.next()).await.unwrap().unwrap().unwrap().into_text().unwrap();
    assert!(said.starts_with("501 PAIR FAILED"), "{said}");
    let mut near = from_elsewhere((OWN, b.plain.0).into()).await;
    assert!(tell(&mut near, "PAIR PASSWORD \"rink kiosk 88\" Old\r\n", "\n").await.contains("501 PAIR FAILED"));
}
