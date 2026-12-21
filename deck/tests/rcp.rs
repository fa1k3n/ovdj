//! rinkdj-deck against a real RCP server (rinkdj-rcp's hub on TCP, on a free port, fake audio): a key press sends
//! the right command, and the key's face follows the server's events (SD-11, SD-13 to SD-15, SD-17, SD-18).

use std::sync::Arc;
use std::time::Duration;

use rcp::core::{Audio, ClipInfo};
use rcp::hub::Hub;
use rcp::server::{Shared, serve};
use rinkdj_deck::helper::{self, Options, Status};
use rinkdj_deck::keys;
use rinkdj_deck::{Event, Frame, KEYS, KeyFace};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::{mpsc, watch};
use tokio::time::timeout;

const WAIT: Duration = Duration::from_secs(5);

/// Another screen on the same server, to set things up and to see what the deck sent.
struct Bench {
    rd: Lines<BufReader<OwnedReadHalf>>,
    wr: OwnedWriteHalf,
}

impl Bench {
    async fn new(at: std::net::SocketAddr) -> Bench {
        let (rd, wr) = TcpStream::connect(at).await.unwrap().into_split();
        let mut b = Bench { rd: BufReader::new(rd).lines(), wr };
        b.send("HELLO 0.1 bench").await;
        b.send("SUBSCRIBE").await;
        b
    }
    async fn send(&mut self, line: &str) {
        self.wr.write_all(format!("{line}\r\n").as_bytes()).await.unwrap();
    }
    /// Lines until one starts with `want`; the line after it (an event's JSON).
    async fn until(&mut self, want: &str) -> String {
        loop {
            let l = timeout(WAIT, self.rd.next_line()).await.unwrap_or_else(|_| panic!("no {want:?} in time")).unwrap().expect("open");
            if l.starts_with(want) {
                return timeout(WAIT, self.rd.next_line()).await.unwrap().unwrap().unwrap();
            }
        }
    }
}

/// Wait until the deck's key shows what `ok` looks for.
async fn face_until(frames: &mut watch::Receiver<Frame>, key: usize, what: &str, ok: impl Fn(&KeyFace) -> bool) -> KeyFace {
    let r = timeout(WAIT, async {
        loop {
            {
                let f = frames.borrow_and_update();
                if ok(&f.keys[key]) {
                    return f.keys[key].clone();
                }
            }
            frames.changed().await.unwrap();
        }
    })
    .await;
    r.unwrap_or_else(|_| panic!("key {key} never {what}: {:?}", frames.borrow().keys[key]))
}

#[tokio::test(flavor = "multi_thread")]
async fn keys_send_commands_and_faces_follow_the_events() {
    // The lanes of a normal match (#47: nothing is built in).
    let mut core = rcp::script::standard();
    core.media.insert("goals/rock-the-rink".into(), ClipInfo { length: 95_000, title: None, artist: None, art: None });
    let shared = Shared::new(Hub::new(core), Arc::new(|_: &Audio| {}));
    let tcp = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let ws = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = tcp.local_addr().unwrap();
    tokio::spawn(serve(shared, tcp, ws, None));

    let mut bench = Bench::new(at).await;
    bench.send("LOADBG 1-60 goals/rock-the-rink").await;
    bench.until("101 LOADBG").await;

    let dir = std::env::temp_dir().join(format!("rinkdj-deck-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let opts = Options { addr: at.to_string(), name: "deck-test".into(), config: dir.join("deck.json") };
    let (frames_tx, mut frames) = watch::channel(Frame { keys: vec![KeyFace::default(); KEYS], skin: String::new(), brightness: 0 });
    let (keys_tx, keys_rx) = mpsc::unbounded_channel();
    let (status_tx, mut status) = mpsc::unbounded_channel();
    let helper = tokio::spawn(helper::run(opts, frames_tx, keys_rx, status_tx));
    let press = |key: usize, down: bool| keys_tx.send(Event::Key { key, down }).unwrap();

    assert_eq!(timeout(WAIT, status.recv()).await.unwrap(), Some(Status::Rcp(false)));
    assert_eq!(timeout(WAIT, status.recv()).await.unwrap(), Some(Status::Rcp(true)));
    let home = face_until(&mut frames, 0, "shows Home goal cued", |f| f.label == "Home goal" && f.sub.starts_with("Cued")).await;
    assert!(!home.lit && home.press);
    assert_eq!(frames.borrow().skin, "lcars", "the default settings");
    assert_eq!((home.icon.as_str(), home.color.as_str()), ("goal", "home"), "no look of its own: picked by the name");

    // The lane's own colour and icon, set on another screen, and a lane made a sound-effect pad (SD-17, SD-18).
    bench.send(r#"LANE SET 1-60 COLOR #AA3311 ICON "M4 4h16v16H4z""#).await;
    bench.send("LANE SET 2-10 PAD ON ICON crowd").await;
    let home = face_until(&mut frames, 0, "takes the lane's look", |f| f.color == "#aa3311").await;
    assert_eq!(home.icon, "M4 4h16v16H4z");
    face_until(&mut frames, keys::MORE, "shows Crowd SFX as a sound-effect pad", |f| f.label == "Crowd SFX" && f.icon == "crowd").await;
    assert!(frames.borrow().keys[6].is_blank(), "it left the top row");
    bench.send("LANE SET 1-60 COLOR NONE ICON NONE").await;
    face_until(&mut frames, 0, "picks its look again", |f| f.color == "home" && f.icon == "goal").await;

    // A tap on the cued pad plays it; the key lights from the PLAY event, with the time left.
    press(0, true);
    press(0, false);
    let play = bench.until("101 PLAY").await;
    assert!(play.contains(r#""layer":"1-60""#), "{play}");
    let lit = face_until(&mut frames, 0, "lit", |f| f.lit).await;
    assert!(lit.sub.ends_with("left"), "{lit:?}");
    face_until(&mut frames, keys::NOW_TITLE, "shows the title", |f| f.label == "Rock The Rink").await;

    // A tap on the playing pad stops it with a fade (STOP lane MIX 800).
    press(0, true);
    let end = bench.until("101 END").await;
    assert!(end.contains(r#""reason":"STOPPED""#), "{end}");
    face_until(&mut frames, 0, "goes dark", |f| !f.lit).await;

    // Announce ducks every channel; the key lights from the MIXER event.
    press(keys::ANNOUNCE, true);
    let duck = bench.until("101 MIXER").await;
    assert!(duck.contains(r#""level":0.2"#), "{duck}");
    face_until(&mut frames, keys::ANNOUNCE, "lit", |f| f.lit).await;

    // A score key acts only when held: a short press does nothing, a 2 s hold sets the score.
    press(keys::HOME_UP, true);
    tokio::time::sleep(Duration::from_millis(300)).await;
    press(keys::HOME_UP, false);
    press(keys::HOME_UP, true);
    let info = bench.until("101 MATCHINFO").await;
    assert!(info.contains(r#""home":1"#), "one goal, not two: {info}");
    face_until(&mut frames, keys::SCORE, "shows 1–0", |f| f.big == "1–0").await;

    // The settings file is read again when it changes.
    std::fs::write(dir.join("deck.json"), r#"{"skin":"solarized-light","brightness":30}"#).unwrap();
    timeout(WAIT, async {
        while frames.borrow().skin != "solarized-light" {
            frames.changed().await.unwrap();
        }
    })
    .await
    .expect("the new skin");
    assert_eq!(frames.borrow().brightness, 30);

    // The device side going away stops the helper.
    drop(keys_tx);
    timeout(WAIT, helper).await.expect("the helper stops").unwrap();
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test]
async fn without_a_server_the_keys_say_so_and_it_keeps_trying() {
    // A free port that nothing listens on.
    let at = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap();
    let dir = std::env::temp_dir().join(format!("rinkdj-deck-test-off-{}", std::process::id()));
    let opts = Options { addr: at.to_string(), name: "deck-test".into(), config: dir.join("deck.json") };
    let (frames_tx, mut frames) = watch::channel(Frame { keys: vec![KeyFace::default(); KEYS], skin: String::new(), brightness: 0 });
    let (keys_tx, keys_rx) = mpsc::unbounded_channel();
    let (status_tx, _status) = mpsc::unbounded_channel();
    let helper = tokio::spawn(helper::run(opts, frames_tx, keys_rx, status_tx));
    let f = face_until(&mut frames, keys::NOW_LANE, "says not connected", |f| f.sub == "Not connected").await;
    assert!(!f.press);
    keys_tx.send(Event::Key { key: keys::STOP_MUSIC, down: true }).unwrap();
    assert!(!frames.borrow().keys.iter().any(|k| k.press), "nothing acts without the server");
    drop(keys_tx);
    timeout(WAIT, helper).await.expect("the helper stops").unwrap();
}
