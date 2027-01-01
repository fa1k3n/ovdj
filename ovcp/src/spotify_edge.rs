//! The Spotify edge (feature `spotify`): the hub's Spotify jobs carried out with ovdj-spotify, Spotify's status
//! and failures handed to the hub, and the player page with its WebSocket served at `/spotify/player` on the
//! OVCP WebSocket's port. The sound of Spotify's player is a source in the sound edge ([`crate::sound`]).

use std::sync::Arc;

use axum::Router;
use axum::extract::ws::WebSocketUpgrade;
use axum::extract::{Query, State};
use axum::response::{Html, IntoResponse, Response};
use axum::routing::get;
use ovdj_names::msg;
use spotify::{Failure, Kind, NotKept, Spotify};
use tokio::sync::mpsc;

use crate::door::{Done, Job, JobOp, spotify_json};
use crate::handle::Shared;

/// Hand Spotify's status and failures to the hub, and carry out its jobs.
pub fn start(s: &Shared, sp: Arc<Spotify>, mut fails: mpsc::UnboundedReceiver<Failure>) {
    {
        let (s, sp) = (s.clone(), sp.clone());
        tokio::spawn(async move {
            let mut status = sp.watch();
            loop {
                let v = spotify_json(&status.borrow_and_update().clone());
                s.act(|hub, now| hub.spotify_status(v, now)).await;
                if status.changed().await.is_err() {
                    break;
                }
            }
        });
    }
    {
        let s = s.clone();
        tokio::spawn(async move {
            while let Some(f) = fails.recv().await {
                eprintln!("spotify: {} {}", f.path, f.text);
                s.act(|hub, now| hub.spotify_failed(&f.path, now)).await;
            }
        });
    }
    let (tx, mut rx) = mpsc::unbounded_channel::<Job>();
    s.set_jobs(Arc::new(move |j| {
        let _ = tx.send(j);
    }));
    let s = s.clone();
    // Lookups the server starts by itself (a game type's songs, covers fetched for tracks known without one, #82)
    // go two at a time, so a long list does not flood Spotify; a screen's own lookups never wait for them.
    let background = Arc::new(tokio::sync::Semaphore::new(2));
    tokio::spawn(async move {
        while let Some(job) = rx.recv().await {
            let (s, sp, background) = (s.clone(), sp.clone(), background.clone());
            tokio::spawn(async move {
                let _turn = if matches!(job.op, JobOp::Learn(_)) { background.acquire_owned().await.ok() } else { None };
                // A lookup that hangs answers 503 after the limit (it never holds up the screen's other commands).
                let done = match tokio::time::timeout(crate::handle::LOOKUP, run(&sp, &job.op)).await {
                    Ok(d) => d,
                    Err(_) => {
                        eprintln!("spotify: no answer in {} s", crate::handle::LOOKUP.as_secs());
                        Done::Refused(503)
                    }
                };
                s.act(|hub, now| hub.spotify_done(job, done, now)).await;
            });
        }
    });
}

/// One job. Words for the operator go to the log; the reply has the code.
pub async fn run(sp: &Arc<Spotify>, op: &JobOp) -> Done {
    let refused = |code: u16, e: String| {
        eprintln!("spotify: {e}");
        Done::Refused(code)
    };
    match op {
        JobOp::Waveform(..)
        | JobOp::Thumbnail(_)
        | JobOp::Network(_)
        | JobOp::Update(_)
        | JobOp::OutputLevel(_)
        | JobOp::PlayLog(..)
        | JobOp::Password(_)
        | JobOp::NewPassword(_) => Done::Refused(501), // the server's own (`crate::wave`)
        JobOp::Login(device) => match sp.login(device.as_ref().map(|(d, k)| (d.as_str(), k))) {
            Ok(url) => Done::Url(url),
            Err(e) => refused(503, e),
        },
        JobOp::Code(u, device) => match sp.code(u, device.as_deref()) {
            Ok(()) => Done::Ok,
            Err(e) => refused(403, e),
        },
        JobOp::Module => match sp.fetch_module() {
            Ok(()) => Done::Ok,
            Err(e) => refused(501, e),
        },
        JobOp::Logout => {
            sp.logout(None);
            Done::Ok
        }
        JobOp::App(id) => match sp.set_app(id) {
            Ok(()) => Done::Ok,
            Err(e) => refused(500, e),
        },
        JobOp::Keep(device, on) => match sp.keep(device.as_ref().map(|(d, k)| (d.as_str(), k)), *on).await {
            Ok(()) => Done::Ok,
            Err(NotKept::NotYours) => Done::Because(403, msg!("refused.spotify_device")),
            Err(NotKept::Failed(e)) => {
                eprintln!("spotify: cannot keep the login: {e}");
                Done::Because(500, msg!("refused.spotify_not_kept"))
            }
        },
        JobOp::Here(device, key) => {
            sp.here(device, key.clone());
            Done::Ok
        }
        JobOp::Gone(device, tokens) => {
            sp.device_gone(device, tokens);
            Done::Ok
        }
        JobOp::Over(why) => {
            sp.logout(Some(why.clone()));
            Done::Ok
        }
        JobOp::Find(want) => match sp.find(want).await {
            Ok(f) => Done::Found(f),
            Err(e) => refused(lookup_code(&e), format!("a search: {e}")),
        },
        JobOp::Link(l) | JobOp::Length { clip: l, .. } | JobOp::Learn(l) => {
            let Some(link) = spotify::parse_link(l) else { return refused(403, format!("{l}: not a Spotify track, album or playlist")) };
            if matches!(op, JobOp::Length { .. } | JobOp::Learn(_)) && link.kind != Kind::Track {
                return refused(404, format!("{l}: not a track"));
            }
            match sp.lookup(&link).await {
                Ok(t) => Done::Tracks(t),
                Err(e) if e == spotify::NOT_YOURS => Done::Because(404, msg!("refused.spotify_not_yours")),
                Err(e) if e == spotify::ASK_AGAIN => Done::Because(503, msg!("refused.spotify_ask_again")),
                Err(e) => refused(lookup_code(&e), format!("{l}: {e}")),
            }
        }
    }
}

/// 503 when Spotify cannot answer now (not logged in, not reached, busy); else 404.
fn lookup_code(e: &str) -> u16 {
    if ["Log in", "Cannot reach", "busy", "expired", "renew", "without"].iter().any(|w| e.contains(w)) { 503 } else { 404 }
}

#[derive(serde::Deserialize)]
struct PageKey {
    #[serde(default)]
    key: String,
}

/// `/spotify/player` and its WebSocket, for the browser the server starts; only with the key it was given.
pub fn routes(sp: Arc<Spotify>) -> Router {
    Router::new().route("/spotify/player", get(|| async { Html(spotify::browser::page()) })).route("/spotify/player/ws", get(page_ws)).with_state(sp)
}

async fn page_ws(ws: WebSocketUpgrade, Query(k): Query<PageKey>, State(sp): State<Arc<Spotify>>) -> Response {
    if !sp.page_key_ok(&k.key) {
        return axum::http::StatusCode::FORBIDDEN.into_response();
    }
    ws.on_upgrade(move |sock| sp.page_connected(sock)).into_response()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: RP-27, RP-52.
    #[test]
    fn lookup_failures_have_codes() {
        assert_eq!(lookup_code("Log in to Spotify first"), 503);
        assert_eq!(lookup_code("Cannot reach Spotify: timeout"), 503);
        assert_eq!(lookup_code("Cannot get the track: Not found"), 404);
    }

    /// Requirements: RP-51, RP-242.
    #[tokio::test]
    async fn the_simulation_answers_jobs() {
        let (tx, _rx) = mpsc::unbounded_channel();
        let dir = std::env::temp_dir().join(format!("ovcp-spotify-sim-{}", std::process::id()));
        let sp = Spotify::new(dir, spotify::Options::new(true), tx);
        let Done::Url(url) = run(&sp, &JobOp::Login(None)).await else { panic!("a sign-in page") };
        let state = url.split("state=").nth(1).unwrap().split('&').next().unwrap();
        assert_eq!(run(&sp, &JobOp::Code(format!("http://127.0.0.1:8898/login?code=c&state={state}"), None)).await, Done::Ok);
        assert_eq!(sp.status().state, "ready");
        let id = "4uLU6hMCjMI75M1A2tKUQC";
        let Done::Tracks(t) = run(&sp, &JobOp::Link(format!("https://open.spotify.com/album/{id}"))).await else { panic!("tracks") };
        assert_eq!(t.len(), 3);
        let length = JobOp::Length { clip: format!("spotify:album:{id}"), then: crate::line::Command::Version };
        assert_eq!(run(&sp, &length).await, Done::Refused(404), "only a track has a length");
        assert_eq!(run(&sp, &JobOp::Link("nonsense".into())).await, Done::Refused(403));
        // a playlist that Spotify does not give, and one that a login from before #922 cannot read (RP-242)
        for (of, code) in [("0000", 404), ("0002", 503)] {
            let list = JobOp::Link(format!("https://open.spotify.com/playlist/{of}{}", &id[4..]));
            assert!(matches!(run(&sp, &list).await, Done::Because(c, _) if c == code), "{of}");
        }
        let want = spotify::Wanted { title: "Rock".into(), artist: "The Rink".into(), ms: 100_000, isrc: None };
        let Done::Found(f) = run(&sp, &JobOp::Find(want)).await else { panic!("suggestions") };
        assert_eq!(f[0].track.title, "Rock");
        assert_eq!(run(&sp, &JobOp::Logout).await, Done::Ok);
    }
}
