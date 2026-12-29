//! The notices (#404) against a fake address.
//! Requirements: RP-177.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::Router;
use axum::http::StatusCode;
use axum::routing::post;
use ovcp::automation::Automation;
use ovcp::config::Config;
use ovcp::handle::Shared;
use ovcp::hub::Hub;
use ovcp::ovr;

type Got = Arc<Mutex<Vec<String>>>;

async fn address(got: Got) -> String {
    let port = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let at = format!("http://{}/topic", port.local_addr().unwrap());
    let app = Router::new().route(
        "/topic",
        post(move |b: String| {
            got.lock().unwrap().push(b);
            std::future::ready(StatusCode::OK)
        }),
    );
    tokio::spawn(async move { axum::serve(port, app).await });
    at
}

async fn came(got: &Got, n: usize) -> Vec<String> {
    for _ in 0..200 {
        if got.lock().unwrap().len() >= n {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(100)).await; // and no more than those
    // without the time of the day, which is after the arena's name
    got.lock().unwrap().iter().map(|t| t.replacen(|c: char| c.is_ascii_digit(), "", 4)).collect()
}

const FAILS: &str = r#"return { name = "Fails", params = { lane = { type = "lane", label = "Lane" } }, run = function(p)
  ovdj.on("song_start", function(e) error("Hugo Ekström scored") end)
end }"#;

#[tokio::test]
async fn what_goes_wrong_is_told_once_and_without_songs_or_people() {
    let got = Got::default();
    let url = address(got.clone()).await;
    let set = Config::parse(&format!("[notice]\nurl = \"{url}\"\narena = \"Ishallen\"\n")).unwrap().notice;
    let mut core = ovcp::script::standard();
    core.media.insert("goals/a".into(), ovcp::core::ClipInfo { length: 60_000, title: Some("Secret Song".into()), ..Default::default() });
    let mut hub = Hub::new(core, Automation::boxed());
    hub.scripts(&[("fails".into(), FAILS.into())], 0);
    (hub.game.gametime, hub.game.matchdata) = ovcp::game::OVR;
    hub.game.poller = true;
    let id = hub.connect();
    let shared = Shared::new(hub, Arc::new(|_| {}));
    shared.set_notices(ovcp::notice::start(set.told().expect("an address")));

    // an output that was there is lost, and comes and goes
    for state in ["missing", "ok", "lost", "ok", "lost"] {
        shared.act(|h, now| h.output_of(1, 1, state, None, None, now)).await;
    }
    assert_eq!(came(&got, 1).await, ["Ishallen :: The sound output of default is lost."]);

    // OVR stops before the game: not a word. During it: once.
    shared.act(|h, now| h.line(id, "MATCH GAME 1", now)).await;
    for _ in 0..5 {
        shared.act(|h, _| h.feed_failed(ovcp::game::Source::Ovr, "1")).await;
    }
    let live = ovr::parse_events(include_str!("ovr/events-live-1.html")).unwrap();
    shared.act(|h, _| h.feed_page(ovcp::game::Source::Ovr, "1", live)).await;
    for _ in 0..5 {
        shared.act(|h, _| h.feed_failed(ovcp::game::Source::Ovr, "1")).await;
    }
    assert_eq!(came(&got, 2).await[1..], ["Ishallen :: OVR stopped answering during the game. The score is by hand until it is back."]);

    // a script that fails: its name, and not what it says
    shared.act(|h, now| h.line(id, r#"AUTOMATION ADD fails PARAMS {"lane":"1-60"}"#, now)).await;
    shared.act(|h, now| h.line(id, "PLAY 1-60 goals/a", now)).await;
    assert_eq!(came(&got, 3).await[2..], ["Ishallen :: The automation fails failed and was switched off."]);
}

#[test]
fn it_is_off_unless_an_address_is_named() {
    assert!(Config::parse("[notice]\narena = \"Ishallen\"\n").unwrap().notice.told().is_none());
    let e = Config::parse("[notice]\nurl = \"ntfy.sh/x\"\n").unwrap_err();
    assert!(e.contains("line 2") && e.contains("https://"), "{e}");
}
