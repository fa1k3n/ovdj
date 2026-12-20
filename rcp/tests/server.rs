//! RCP over TCP and WebSocket at once, on one hub: a screen on each sees what the other does.

use std::collections::VecDeque;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use rcp::core::{Audio, ClipInfo, Core};
use rcp::hub::Hub;
use rcp::line::Addr;
use rcp::server::{Shared, serve};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::time::timeout;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

const WAIT: Duration = Duration::from_secs(5);

struct TcpScreen {
    rd: Lines<BufReader<OwnedReadHalf>>,
    wr: OwnedWriteHalf,
}

impl TcpScreen {
    async fn new(at: SocketAddr) -> TcpScreen {
        let (rd, wr) = TcpStream::connect(at).await.unwrap().into_split();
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
        let (sock, _) = tokio_tungstenite::connect_async(format!("ws://{at}/rcp")).await.unwrap();
        WsScreen { sock, got: VecDeque::new() }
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

#[tokio::test]
async fn a_screen_on_tcp_and_one_on_websocket_share_the_hub() {
    let mut core = Core::new();
    core.media.insert("goals/a".into(), ClipInfo { length: 100_000, title: None, artist: None });
    let played: Arc<Mutex<Vec<Audio>>> = Arc::default();
    let p = played.clone();
    let shared = Shared::new(Hub::new(core), Arc::new(move |a: &Audio| p.lock().unwrap().push(a.clone())));
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let (tcp_at, ws_at) = (tcp.local_addr().unwrap(), ws.local_addr().unwrap());
    // The screen's files on the WebSocket port.
    let web = std::env::temp_dir().join(format!("rinkdj-rcp-web-{}", std::process::id()));
    std::fs::create_dir_all(&web).unwrap();
    std::fs::write(web.join("index.html"), "<!DOCTYPE html><title>screen</title>").unwrap();
    tokio::spawn(serve(shared, tcp, ws, Some(web.clone())));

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
    assert_eq!(tablet.next().await, "101 QUEUE", "the stopped song went to Played");
    tablet.next().await;

    let lane = Addr { channel: 1, layer: Some(60) };
    assert_eq!(*played.lock().unwrap(), [Audio::Start { lane, clip: "goals/a".into(), from: 0, fade_in: 0 }, Audio::Stop { lane, fade: 0 }]);

    // BYE closes the WebSocket.
    tablet.send("BYE").await;
    assert_eq!(tablet.next().await, "202 BYE OK");
    let end = timeout(WAIT, tablet.sock.next()).await.expect("closed in time");
    assert!(matches!(end, None | Some(Ok(Message::Close(_))) | Some(Err(_))), "{end:?}");

    // `/` is the web folder's index.html, next to `/rcp`.
    let mut http = TcpStream::connect(ws_at).await.unwrap();
    http.write_all(b"GET / HTTP/1.1\r\nHost: x\r\nConnection: close\r\n\r\n").await.unwrap();
    let mut got = String::new();
    timeout(WAIT, tokio::io::AsyncReadExt::read_to_string(&mut http, &mut got)).await.expect("in time").unwrap();
    assert!(got.starts_with("HTTP/1.1 200"), "{got}");
    assert!(got.contains("<title>screen</title>"), "{got}");
    let _ = std::fs::remove_dir_all(&web);
}

/// A server on free ports, closing connections silent for `idle`.
async fn start(hub: Hub, idle: Duration) -> (SocketAddr, SocketAddr) {
    let shared = Shared::new(hub, Arc::new(|_: &Audio| {})).with_idle(idle);
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = (tcp.local_addr().unwrap(), ws.local_addr().unwrap());
    tokio::spawn(serve(shared, tcp, ws, None));
    at
}

#[tokio::test]
async fn a_silent_connection_is_closed_and_a_pinging_one_stays() {
    let (tcp_at, ws_at) = start(Hub::new(Core::new()), Duration::from_millis(400)).await;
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
#[cfg(feature = "ovr")]
#[tokio::test]
async fn a_slow_lookup_holds_up_nothing() {
    let site = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    rcp::ovr_fetch::use_base(&format!("http://{}", site.local_addr().unwrap()));
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((sock, _)) = site.accept().await {
            held.push(sock); // accepted, never answered
        }
    });
    let mut hub = Hub::new(Core::new());
    hub.game.lists = true;
    let (tcp_at, _) = start(hub, Duration::from_secs(15)).await;
    let mut bench = TcpScreen::new(tcp_at).await;
    bench.send("REQ g MATCH GAMES\r\nREQ p PING\r\n").await;
    let first = timeout(Duration::from_secs(1), bench.rd.next_line()).await.expect("the PING answered at once").unwrap();
    assert_eq!(first.as_deref(), Some("RES p 201 PING OK"));
}
