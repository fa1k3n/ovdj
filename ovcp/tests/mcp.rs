//! MCP (#318) over HTTP, as a client sends it: what it may read and change, what it may not, and who is let in.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ovcp::core::{Audio, ClipInfo};
use ovcp::handle::Shared;
use ovcp::hub::{Hub, Out};
use ovcp::pair::Pairing;
use ovcp::server::Net;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpSocket};

const NOW: &str = "2026-07-28";

struct Box_ {
    at: SocketAddr,
    s: Shared,
    dir: tempfile::TempDir,
    played: Arc<Mutex<Vec<Audio>>>,
}

fn song(title: &str, length: u64, style: Option<&str>, tempo: Option<u32>) -> ClipInfo {
    ClipInfo { length, title: Some(title.into()), style: style.map(String::from), tempo, ..Default::default() }
}

/// The lanes of a normal match and a few songs, one of them Spotify's. 127.0.0.2 is another computer.
async fn start() -> Box_ {
    let mut core = ovcp::script::standard();
    for (clip, info) in [
        ("goals/rock", song("Rock the Rink", 95_000, Some("Rock"), Some(142))),
        ("goals/horn", song("Horn", 8_000, None, None)),
        ("pause/organ \"loop\"", song("Organ loop", 60_000, Some("Organ"), Some(96))),
        ("spotify:track:4uLU6hMCjMI75M1A2tKUQC", song("A secret title", 200_000, None, None)),
    ] {
        core.media.insert(clip.into(), info);
    }
    let mut n = 0u8;
    let random = move |b: &mut [u8]| b.iter_mut().for_each(|x| (*x, n) = (n, n.wrapping_add(37)));
    let hub = Hub::new(core, ovcp::automation::Automation::boxed()).with_pairing(Pairing::new(Box::new(random)));
    let played: Arc<Mutex<Vec<Audio>>> = Arc::default();
    let p = played.clone();
    let s = Shared::new(hub, Arc::new(move |a: &Audio| p.lock().unwrap().push(a.clone())));
    let l = TcpListener::bind("0.0.0.0:0").await.unwrap();
    let at = SocketAddr::from((Ipv4Addr::LOCALHOST, l.local_addr().unwrap().port()));
    let dir = tempfile::tempdir().unwrap();
    tokio::spawn(ovcp::mcp::serve(Net::new(s.clone()).with_trusted(|ip| ip == Ipv4Addr::LOCALHOST), l, dir.path().join("types")));
    Box_ { at, s, dir, played }
}

/// A request from this address: the status, and the answer.
async fn http(at: SocketAddr, from: [u8; 4], host: &str, more: &str, body: &Value) -> (u16, Value) {
    let sock = TcpSocket::new_v4().unwrap();
    sock.bind(SocketAddr::from((from, 0))).unwrap();
    let mut c = sock.connect(at).await.unwrap();
    let body = body.to_string();
    let head = format!(
        "POST /mcp HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\nContent-Length: {}\r\n{more}\r\n",
        body.len()
    );
    c.write_all((head + &body).as_bytes()).await.unwrap();
    let mut got = Vec::new();
    tokio::time::timeout(Duration::from_secs(5), c.read_to_end(&mut got)).await.expect("an answer in time").unwrap();
    let got = String::from_utf8(got).unwrap();
    let status = got.split(' ').nth(1).unwrap().parse().unwrap();
    let json = got.find('{').and_then(|a| got.rfind('}').and_then(|b| serde_json::from_str(&got[a..=b]).ok())).unwrap_or_default();
    (status, json)
}

fn request(method: &str, mut params: Value) -> (String, Value) {
    let name = params["name"].as_str().map(|n| format!("Mcp-Name: {n}\r\n")).unwrap_or_default();
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": NOW,
        "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "1"},
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    (format!("MCP-Protocol-Version: {NOW}\r\nMcp-Method: {method}\r\n{name}"), json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}))
}

impl Box_ {
    async fn ask(&self, method: &str, params: Value) -> Value {
        let (head, body) = request(method, params);
        let (status, v) = http(self.at, [127, 0, 0, 1], "localhost", &head, &body).await;
        assert_eq!(status, 200, "{v}");
        v["result"].clone()
    }

    /// A tool's answer, or its refusal.
    async fn call(&self, tool: &str, args: Value) -> Result<Value, String> {
        let r = self.ask("tools/call", json!({"name": tool, "arguments": args})).await;
        if r["isError"] == true { Err(r["content"][0]["text"].as_str().unwrap().into()) } else { Ok(r["structuredContent"].clone()) }
    }

    /// A line from a screen beside it.
    async fn screen(&self, line: &str) -> Vec<String> {
        let mut said = Vec::new();
        self.s
            .act(|hub, now| {
                let id = hub.connect();
                let mut out = hub.line(id, line, now);
                said = out.lines.extract_if(.., |(i, _)| *i == id).map(|(_, l)| l).collect();
                hub.disconnect(id);
                out
            })
            .await;
        assert!(said[0].starts_with('2'), "{line}: {said:?}");
        said
    }

    async fn songs(&self, lane: &str) -> Vec<String> {
        let v = self.call("lane_songs", json!({"lane": lane})).await.unwrap();
        v["songs"].as_array().unwrap().iter().map(|s| s["song"].as_str().unwrap().into()).collect()
    }

    fn types(&self) -> PathBuf {
        self.dir.path().join("types")
    }
}

/// Requirements: RP-156, RP-157.
#[tokio::test]
async fn a_client_of_today_and_one_from_before_find_the_same_tools() {
    let b = start().await;
    let d = b.ask("server/discover", json!({})).await;
    assert!(d["supportedVersions"].as_array().unwrap().contains(&NOW.into()), "{d}");
    assert!(d["instructions"].as_str().unwrap().contains("nothing here plays"));
    let now = b.ask("tools/list", json!({})).await["tools"].clone();

    let init = json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {"name": "old", "version": "1"}}});
    let (status, v) = http(b.at, [127, 0, 0, 1], "127.0.0.1:5272", "", &init).await;
    assert_eq!((status, &v["result"]["protocolVersion"]), (200, &"2025-11-25".into()), "{v}");
    let list = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"});
    let (_, v) = http(b.at, [127, 0, 0, 1], "localhost", "MCP-Protocol-Version: 2025-11-25\r\n", &list).await;
    assert_eq!(v["result"]["tools"], now);

    let mut names: Vec<&str> = now.as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
    names.sort_unstable();
    let all = [
        "add_lane",
        "add_songs",
        "check_before_game",
        "find_music",
        "lane_songs",
        "list_game_types",
        "make_game_type",
        "read_game_type",
        "remove_song",
        "rename_lane",
        "save_game_type",
        "show_info",
    ];
    assert_eq!(names, all, "no more than planning");
    for t in now.as_array().unwrap() {
        let reads = ["check_before_game", "find_music", "lane_songs", "list_game_types", "read_game_type", "show_info"]
            .contains(&t["name"].as_str().unwrap());
        assert_eq!(t["annotations"]["readOnlyHint"], reads, "{t}");
        assert_eq!(t["inputSchema"]["type"], "object", "{t}");
    }
}

/// Requirements: RP-212.
#[tokio::test]
async fn a_model_asks_whether_the_show_is_ready() {
    let b = start().await;
    let v = b.call("check_before_game", json!({})).await.unwrap();
    let songs = v["checks"].as_array().unwrap().iter().find(|c| c["what"] == "songs").unwrap();
    assert_eq!(*songs, json!({"what": "songs", "is": "warn", "says": "There are no songs in the shortcuts yet."}), "{v}");
}

/// Requirements: RP-157.
#[tokio::test]
async fn songs_are_found_added_and_removed_as_a_screen_does() {
    let b = start().await;
    let v = b.call("show_info", json!({})).await.unwrap();
    assert_eq!(
        v["buses"][0]["lanes"][0],
        json!({"lane": "1-10", "name": "Intermission", "songs": 0, "plays_now": false, "is_set_to": ["plays_on", "loops", "comes_back"], "crossfade_ms": 2000})
    );

    let v = b.call("find_music", json!({"sort": "tempo", "descending": true})).await.unwrap();
    let found: Vec<&str> = v["songs"].as_array().unwrap().iter().map(|s| s["song"].as_str().unwrap()).collect();
    assert_eq!(found, ["goals/rock", "pause/organ \"loop\"", "goals/horn"], "fast first, unknown last, and none of Spotify's");
    let v = b.call("find_music", json!({"text": "RINK rock", "style": "rock", "folder": "goals/"})).await.unwrap();
    assert_eq!((&v["found"], &v["songs"][0]["length_s"]), (&1.into(), &95.0.into()));

    let v = b.call("add_songs", json!({"lane": "1-20", "songs": ["goals/rock", "pause/organ \"loop\""]})).await.unwrap();
    assert_eq!((&v["first_number"], &v["songs_now"]), (&1.into(), &2.into()));
    b.call("add_songs", json!({"lane": "1-20", "songs": ["goals/horn"], "number": 2})).await.unwrap();
    assert_eq!(b.songs("1-20").await, ["goals/rock", "goals/horn", "pause/organ \"loop\""]);

    let e = b.call("add_songs", json!({"lane": "1-20", "songs": ["goals/rock", "goals/none"]})).await.unwrap_err();
    assert!(e.contains("goals/none") && !e.contains("goals/rock"), "{e}");
    assert!(b.call("add_songs", json!({"lane": "1-20", "songs": ["goals/rock"], "number": 9})).await.is_err());
    assert!(b.call("add_songs", json!({"lane": "1-20", "songs": ["spotify:track:4uLU6hMCjMI75M1A2tKUQC"]})).await.is_err());
    assert_eq!(b.songs("1-20").await.len(), 3, "all or none");

    let e = b.call("remove_song", json!({"lane": "1-20", "number": 1, "song": "goals/horn"})).await.unwrap_err();
    assert!(e.contains("goals/rock"), "another song has that number: {e}");
    b.call("remove_song", json!({"lane": "1-20", "number": 1, "song": "goals/rock"})).await.unwrap();
    assert_eq!(b.songs("1-20").await, ["goals/horn", "pause/organ \"loop\""]);
    assert!(b.played.lock().unwrap().iter().all(|a| !matches!(a, Audio::Start { .. })), "nothing was heard");
}

/// Requirements: RP-157.
#[tokio::test]
async fn the_rest_of_a_mix_does_not_join_the_song_before() {
    let b = start().await;
    for l in ["goals/horn", "goals/rock", "goals/rock SEEK 1000 LENGTH 5000 AUTO MIX 500"] {
        b.screen(&format!("LOADBG 1-60 {l}")).await;
    }
    b.call("remove_song", json!({"lane": "1-60", "number": 2, "song": "goals/rock"})).await.unwrap();
    let v = b.call("lane_songs", json!({"lane": "1-60"})).await.unwrap();
    let left = &v["songs"][1];
    assert_eq!((&left["plays_from_s"], &left["plays_to_s"], left.get("follows_by_itself")), (&1.0.into(), &6.0.into(), None), "{v}");
}

/// Requirements: RP-157.
#[tokio::test]
async fn a_lane_that_plays_is_not_changed() {
    let b = start().await;
    b.call("add_songs", json!({"lane": "1-20", "songs": ["goals/rock", "goals/horn"]})).await.unwrap();
    b.screen("PLAY 1-20").await;
    // Paused and covered count too.
    for l in ["PING", "PAUSE 1-20", "PLAY 1-60 goals/horn"] {
        b.screen(l).await;
        for (tool, args) in [
            ("add_songs", json!({"lane": "1-20", "songs": ["goals/horn"]})),
            ("remove_song", json!({"lane": "1-20", "number": 2, "song": "goals/horn"})),
            ("rename_lane", json!({"lane": "1-20", "name": "x"})),
        ] {
            let e = b.call(tool, args).await.unwrap_err();
            assert!(e.contains("plays now"), "{tool} after {l}: {e}");
        }
    }
    let v = b.call("lane_songs", json!({"lane": "1-20"})).await.unwrap();
    assert_eq!((&v["plays_now"], &v["name"], v["songs"].as_array().unwrap().len()), (&true.into(), &"Break music".into(), 2));
    b.call("add_songs", json!({"lane": "1-40", "songs": ["goals/horn"]})).await.expect("another lane may be changed meanwhile");
}

/// Requirements: RP-157.
#[tokio::test]
async fn lanes_are_made_and_renamed() {
    let b = start().await;
    let v = b
        .call("add_lane", json!({"bus": 1, "name": "Warm \"up\"", "plays_on": true, "loops": true, "color": "#4AD07A", "icon": "drum"}))
        .await
        .unwrap();
    assert_eq!(v["lane"], "1-70", "over the others");
    b.call("rename_lane", json!({"lane": "1-70", "name": "Warm-up"})).await.unwrap();
    let l = b.screen("LANE LIST 1").await;
    assert_eq!(l[7], "1-70 Warm-up RESUME OFF AUTO ON MIX 2000 LOOP ON COLOR #4ad07a ICON drum");
    let e = b.call("add_lane", json!({"bus": 7, "name": "x"})).await.unwrap_err();
    assert!(e.contains("no bus 7"), "{e}");
    for bad in [json!({"bus": 1, "name": " "}), json!({"bus": 1, "name": "x", "icon": "<svg>"}), json!({"bus": 1, "name": "x", "color": "red"})] {
        assert!(b.call("add_lane", bad).await.is_err());
    }
    assert!(b.call("rename_lane", json!({"lane": "9-1", "name": "x"})).await.unwrap_err().contains("channel 9 is not in"));
}

/// Requirements: RP-157.
#[tokio::test]
async fn game_types_are_made_and_saved_and_the_show_stays() {
    let b = start().await;
    b.call("add_songs", json!({"lane": "1-60", "songs": ["goals/rock"]})).await.unwrap();
    let v = b.call("save_game_type", json!({"name": "Home/games", "description": "For the A team"})).await.unwrap();
    assert_eq!((&v["lanes"], &v["replaced"]), (&7.into(), &false.into()));
    let path = b.types().join("Home games.json");

    // What the desk keeps in the file for itself stays, and so does the description.
    let mut file: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    file["client"] = json!({"deck": [1]});
    std::fs::write(&path, file.to_string()).unwrap();
    assert!(b.call("save_game_type", json!({"name": "Home/games"})).await.unwrap_err().contains("already"));
    b.call("save_game_type", json!({"name": "Home/games", "replace": true})).await.unwrap();
    let file: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!((&file["client"], &file["description"]), (&json!({"deck": [1]}), &"For the A team".into()));

    let lanes = json!([
        {"bus": 1, "name": "Break", "plays_on": true, "loops": true, "songs": ["pause/organ \"loop\""]},
        {"bus": 1, "name": "Goal", "icon": "horn", "songs": ["goals/rock", "goals/horn"]},
        {"bus": 2, "name": "Horn", "shuffles": true},
    ]);
    b.call("make_game_type", json!({"name": "F14", "lanes": lanes})).await.unwrap();
    let v = b.call("read_game_type", json!({"name": "f14"})).await.unwrap();
    assert_eq!(v["lanes"][1], json!({"lane": "1-20", "name": "Goal", "is_set_to": [], "crossfade_ms": null, "songs": ["goals/rock", "goals/horn"]}));
    let v = b.call("list_game_types", json!({})).await.unwrap();
    assert_eq!((&v["game_types"][0]["name"], &v["game_types"][0]["songs"]), (&"F14".into(), &3.into()));
    assert_eq!(b.songs("1-20").await.len(), 0, "the show is as it was");
    // The engine loads what was made.
    let text = std::fs::read_to_string(b.types().join("F14.json")).unwrap();
    let one: Value = serde_json::from_str(&text).unwrap();
    b.screen(&format!("GAMETYPE LOAD {one}")).await;
    assert_eq!(b.songs("1-20").await, ["goals/rock", "goals/horn"]);

    for (lanes, why) in [
        (json!([{"bus": 7, "name": "x"}]), "channel 7"),
        (json!([{"bus": 1, "name": "x", "songs": ["goals/none"]}]), "goals/none"),
        (json!([]), "at least one"),
        (json!([{"bus": 1, "name": "x", "crossfade_ms": 99_999_999}]), "mix"),
    ] {
        let e = b.call("make_game_type", json!({"name": "Bad", "lanes": lanes})).await.unwrap_err();
        assert!(e.contains(why), "{e}");
    }
    assert!(!b.types().join("Bad.json").exists());
}

/// Requirements: RP-157.
#[tokio::test]
async fn a_model_is_told_nothing_of_spotifys() {
    let b = start().await;
    b.screen("LOADBG 1-60 spotify:track:4uLU6hMCjMI75M1A2tKUQC").await;
    b.call("save_game_type", json!({"name": "S"})).await.unwrap();
    for (tool, args) in
        [("lane_songs", json!({"lane": "1-60"})), ("read_game_type", json!({"name": "S"})), ("find_music", json!({})), ("show_info", json!({}))]
    {
        let v = b.call(tool, args).await.unwrap().to_string();
        assert!(!v.contains("4uLU6") && !v.contains("secret"), "{tool}: {v}");
    }
    assert_eq!(b.songs("1-60").await, ["(a Spotify song)"]);
    b.call("remove_song", json!({"lane": "1-60", "number": 1, "song": "(a Spotify song)"})).await.unwrap();
}

/// Requirements: RP-156.
#[tokio::test]
async fn another_computer_needs_a_paired_screens_token() {
    let b = start().await;
    let away = [127, 0, 0, 2];
    let (head, body) = request("tools/call", json!({"name": "add_lane", "arguments": {"bus": 1, "name": "x"}}));
    assert_eq!(http(b.at, away, "10.0.0.5", &head, &body).await.0, 401);
    assert_eq!(http(b.at, away, "10.0.0.5", &format!("{head}Authorization: Bearer nope\r\n"), &body).await.0, 401);

    let pin = |l: Vec<String>| serde_json::from_str::<Value>(&l[1]).unwrap()["pin"].as_str().unwrap().to_string();
    let token = |l: Vec<String>| serde_json::from_str::<Value>(&l[1]).unwrap()["token"].as_str().unwrap().to_string();
    let p = pin(b.screen("PAIR").await);
    let full = token(b.screen(&format!("PAIR {p} Planner")).await);
    let p = pin(b.screen("PAIR").await);
    let reads = token(b.screen(&format!("PAIR {p} Reader READONLY")).await);

    let with = |t: &str, h: &str| format!("{h}Authorization: Bearer {t}\r\n");
    let (status, v) = http(b.at, away, "10.0.0.5", &with(&full, &head), &body).await;
    assert_eq!((status, &v["result"]["structuredContent"]["lane"]), (200, &"1-70".into()), "{v}");
    for (name, args) in [("add_lane", json!({"bus": 1, "name": "x"})), ("save_game_type", json!({"name": "x"}))] {
        let (head, body) = request("tools/call", json!({"name": name, "arguments": args}));
        let (_, v) = http(b.at, away, "10.0.0.5", &with(&reads, &head), &body).await;
        assert!(v["result"]["content"][0]["text"].as_str().unwrap().contains("only a DJ or an Admin"), "{name}: {v}");
    }
    assert!(!b.types().exists(), "nothing was written");
    let (head, body) = request("tools/call", json!({"name": "show_info", "arguments": {}}));
    assert_eq!(http(b.at, away, "10.0.0.5", &with(&reads, &head), &body).await.1["result"]["isError"], false);

    b.screen("UNPAIR Planner").await;
    assert_eq!(http(b.at, away, "10.0.0.5", &with(&full, &head), &body).await.0, 401, "forgotten at once");
}

/// #865. Requirements: RP-156, RP-169.
#[tokio::test]
async fn its_connections_are_counted_and_a_silent_one_is_closed() {
    let hub = Hub::new(ovcp::script::standard(), ovcp::automation::Automation::boxed());
    let net = Net::new(Shared::new(hub, Arc::new(|_: &Audio| {})));
    let net = net.with_trusted(|ip| ip == Ipv4Addr::LOCALHOST).with_idle(std::time::Duration::from_millis(600));
    let (l, tcp, ws) = (
        TcpListener::bind("127.0.0.1:0").await.unwrap(),
        TcpListener::bind("127.0.0.1:0").await.unwrap(),
        TcpListener::bind("127.0.0.1:0").await.unwrap(),
    );
    let (at, web) = (l.local_addr().unwrap(), ws.local_addr().unwrap());
    let dir = tempfile::tempdir().unwrap();
    tokio::spawn(ovcp::mcp::serve(net.clone(), l, dir.path().join("types")));
    tokio::spawn(ovcp::server::serve(net, tcp, ws, None));
    // whether the engine closes it within `ms`
    let closed = async |c: &mut tokio::net::TcpStream, ms: u64| {
        tokio::time::timeout(std::time::Duration::from_millis(ms), c.read(&mut [0; 64])).await.is_ok_and(|r| r.map_or(true, |n| n == 0))
    };
    let from = async |at: SocketAddr| {
        let sock = TcpSocket::new_v4().unwrap();
        sock.bind(SocketAddr::from(([127, 0, 0, 2], 0))).unwrap();
        sock.connect(at).await.unwrap()
    };
    // one other computer has 64, on all the ports together
    let mut all = Vec::new();
    for n in 0..64 {
        all.push(from(if n < 60 { at } else { web }).await);
    }
    assert!(closed(&mut from(at).await, 200).await, "one too many");
    for c in &mut all {
        assert!(closed(c, 5000).await, "a silent one stays");
    }
    assert!(!closed(&mut from(at).await, 200).await, "there is room again");
}

/// Requirements: RP-156.
#[tokio::test]
async fn a_web_page_on_this_computer_is_not_let_in() {
    let b = start().await;
    let (head, body) = request("tools/list", json!({}));
    let ask = async |host: &str, more: &str| http(b.at, [127, 0, 0, 1], host, &format!("{head}{more}"), &body).await.0;
    assert_eq!(ask("localhost:5272", "").await, 200);
    assert_eq!(ask("localhost:5272", "Origin: https://evil.example\r\n").await, 403);
    assert_eq!(ask("evil.example:5272", "").await, 403, "a name pointed at this computer");
    assert_eq!(ask("evil.example:5272", "Origin: http://evil.example:5272\r\n").await, 403);
}

/// Requirements: RP-156.
#[tokio::test]
async fn it_takes_no_screens_place_and_leaves_none_behind() {
    let b = start().await;
    b.call("show_info", json!({})).await.unwrap();
    let mut left = false;
    b.s.act(|hub, _| {
        // The next connection's number is one more than the last; the ones before are gone.
        let id = hub.connect();
        left = (1..id).any(|i| hub.allowed(i, "INFO"));
        hub.disconnect(id);
        Out::default()
    })
    .await;
    assert!(!left);
}
