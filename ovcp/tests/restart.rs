//! The hub on real files: its state saved in DATA/ovcp-state.json and read back by a new hub, as after a restart;
//! a damaged state file gives the backup and a warning; sessions are files in DATA/sessions.

use std::path::{Path, PathBuf};

use ovcp::automation::Automation;
use ovcp::core::{ClipInfo, Core};
use ovcp::disk::{DiskStore, STATE_FILE};
use ovcp::hub::Hub;
use ovdj_store::Loaded;
use serde_json::{Value, json};

fn data() -> PathBuf {
    // a number too: tests that start in the same tick of the clock each have their own
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let i = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    std::env::temp_dir().join(format!("ovdj-restart-{}-{n}-{i}", std::process::id()))
}

/// A server starting on DATA, as `main` does it, with the venue's channels 1 and 2 and no lanes (#47): the hub, and
/// the warning it started with.
fn start(data: &Path) -> (Hub, Option<String>) {
    start_with(data, Core::with_channels([1, 2]))
}

/// The same, with lanes there at the start (as after a game type was loaded): the first start of a test.
fn start_with(data: &Path, mut core: Core) -> (Hub, Option<String>) {
    core.media.insert("goals/glory".into(), ClipInfo { length: 198_000, title: None, artist: None, art: None, ..Default::default() });
    core.media.insert("pause/organ".into(), ClipInfo { length: 60_000, title: None, artist: None, art: None, ..Default::default() });
    let (store, loaded) = DiskStore::open(data).unwrap();
    let mut hub = Hub::new(core, Automation::boxed()).with_store(Box::new(store));
    let warning = match loaded {
        Loaded::Ok(st) => {
            hub.restore(st);
            None
        }
        Loaded::Recovered(st, why) => {
            hub.restore(st);
            hub.warn(why.clone().into());
            Some(why)
        }
        Loaded::Broken(why) => {
            hub.warn(why.clone().into());
            Some(why)
        }
        Loaded::Missing => None,
    };
    (hub, warning)
}

fn send(hub: &mut Hub, id: u64, line: &str) -> Vec<String> {
    hub.line(id, line, 0).lines.into_iter().map(|(_, l)| l).collect()
}

fn state(hub: &mut Hub, id: u64) -> Value {
    serde_json::from_str(&send(hub, id, "INFO")[1]).unwrap()
}

/// Requirements: RP-33.
#[test]
fn a_restarted_hub_has_its_lanes_and_what_they_hold_back_with_nothing_playing() {
    let d = data();
    let (mut hub, warning) = start_with(&d, ovcp::script::standard());
    assert_eq!(warning, None);
    let id = hub.connect();
    for l in [
        r#"LANE ADD 1-35 "Big save" RESUME ON"#,
        "MIXER 1 DUCK 0.4",
        "LOADBG 1-20 pause/organ SEEK 5000",
        "LOADBG 1-20 goals/glory",
        "LANE SET 1-60 AUTO ON MIX 0",
        "LANE SET 1-20 AUTO OFF",
        "PLAY 1-20",
        "MATCH SET SCORE 3 2",
        r#"SESSION SAVE "Derby""#,
    ] {
        let reply = send(&mut hub, id, l);
        assert!(reply[0].starts_with("20"), "{l}: {reply:?}");
    }
    hub.flush();
    drop(hub);
    assert!(d.join(STATE_FILE).exists());
    assert!(d.join("sessions/derby.ovcp.json").exists());

    let (mut hub, warning) = start(&d);
    assert_eq!(warning, None);
    let id = hub.connect();
    let st = state(&mut hub, id);
    let ch = &st["channels"]["1"];
    assert_eq!(ch["duck"], 0.4);
    assert_eq!(ch["layers"]["35"]["name"], "Big save");
    let pause = &ch["layers"]["20"];
    assert_eq!(pause["foreground"], Value::Null, "nothing plays after a restart");
    assert_eq!(pause["background"]["clip"], "pause/organ");
    assert_eq!(pause["background"]["seek"], 5000, "cued again at its start point");
    assert_eq!(pause["waiting"][0]["clip"], "goals/glory");
    assert_eq!((pause["auto"].as_bool(), pause["mix"].as_u64()), (Some(false), Some(2000)), "AUTO is saved");
    assert_eq!((ch["layers"]["60"]["auto"].as_bool(), ch["layers"]["60"]["mix"].as_u64()), (Some(true), Some(0)));
    assert_eq!(ch["layers"]["10"]["auto"], true, "Intermission is AUTO in the standard setup, and the saved state wins");
    assert_eq!(st["channels"]["2"]["layers"]["10"]["name"], "Crowd SFX");
    assert_eq!(st["match"]["score"], serde_json::json!({"home": 3, "away": 2}));
    assert_eq!(st["session"], serde_json::json!({"name": "Derby", "modified": false}));
    assert_eq!(st["warning"], Value::Null);
    assert!(hub.tick(10_000).audio.is_empty(), "and nothing starts by itself");
    assert_eq!(send(&mut hub, id, "SESSION LIST").len(), 3);
    std::fs::remove_dir_all(d).unwrap();
}

/// Requirements: RP-35.
#[test]
fn a_damaged_state_file_is_kept_aside_and_the_backup_used_with_a_warning() {
    let d = data();
    let (mut hub, _) = start_with(&d, ovcp::script::standard());
    let id = hub.connect();
    send(&mut hub, id, r#"LANE ADD 1-35 "Big save""#);
    hub.flush();
    send(&mut hub, id, r#"LANE ADD 1-36 "Line change""#);
    hub.flush();
    drop(hub);
    // Cut off, as by a power cut before this change.
    std::fs::write(d.join(STATE_FILE), "{\"version\":1,\"sho").unwrap();

    let (mut hub, warning) = start(&d);
    let why = warning.expect("a warning");
    assert!(why.contains("damaged") && why.contains("broken-"), "{why}");
    let id = hub.connect();
    let st = state(&mut hub, id);
    assert_eq!(st["warning"], Value::String(why.clone()), "every screen can show it");
    assert_eq!(st["channels"]["1"]["layers"]["35"]["name"], "Big save", "the last save but one");
    assert_eq!(st["channels"]["1"]["layers"]["36"], Value::Null);
    let kept = std::fs::read_dir(&d).unwrap().filter_map(|e| e.ok()).any(|e| e.file_name().to_string_lossy().starts_with("ovcp-state.json.broken-"));
    assert!(kept, "the damaged file is kept aside");
    // A screen that is connected when it happens gets it as an event.
    let id2 = hub.connect();
    send(&mut hub, id2, "SUBSCRIBE STATE");
    let out = hub.warn("test".into());
    let lines: Vec<&str> = out.lines.iter().filter(|(i, _)| *i == id2).map(|(_, l)| l.as_str()).collect();
    assert_eq!(lines[0], "101 WARNING");
    assert!(lines[1].contains(r#""message":"test""#), "{lines:?}");
    std::fs::remove_dir_all(d).unwrap();
}

/// Requirements: RP-33, RP-58, RP-59.
#[test]
fn a_first_start_has_no_lanes_and_a_venue_with_fewer_channels_keeps_the_rest_of_the_state_with_a_warning() {
    let d = data();
    let (mut hub, warning) = start(&d);
    assert_eq!(warning, None);
    let id = hub.connect();
    let st = state(&mut hub, id);
    assert_eq!(st["channels"], serde_json::json!({"1": st["channels"]["1"], "2": st["channels"]["2"]}));
    assert_eq!(st["channels"]["1"]["layers"], serde_json::json!({}), "a new state has no lanes");
    assert_eq!(send(&mut hub, id, r#"LANE ADD 1-20 "Break music""#)[0], "202 LANE OK");
    assert_eq!(send(&mut hub, id, r#"LANE ADD 2-10 "Crowd SFX""#)[0], "202 LANE OK");
    hub.flush();
    drop(hub);
    // The venue now has channel 1 only: its lanes come back, channel 2's are left out and every screen is told.
    let (mut hub, _) = start_with(&d, Core::with_channels([1]));
    let id = hub.connect();
    let st = state(&mut hub, id);
    assert_eq!(st["channels"]["1"]["layers"]["20"]["name"], "Break music");
    assert_eq!(st["channels"]["2"], Value::Null);
    assert!(st["warning"].as_str().is_some_and(|w| w.contains("channel 2,")), "{}", st["warning"]);
    std::fs::remove_dir_all(d).unwrap();
}

/// The clock by hand goes when the server is killed (#459). Requirements: RP-192.
#[test]
fn the_clock_by_hand_goes_on_over_a_restart() {
    use ovcp::playlog::Stamp;
    let state = |hub: &mut Hub, id: u64, now: u64| -> Value { serde_json::from_str(&hub.line(id, "INFO", now).lines[1].1).unwrap() };
    // the wall clock is what the test says it is
    let start_at = |d: &Path, wall: u64| {
        let (store, loaded) = DiskStore::open(d).unwrap();
        let mut hub = Hub::new(ovcp::script::standard(), Automation::boxed()).with_clock(Box::new(move |now| Stamp {
            ms: wall + now,
            up: now,
            sure: true,
            text: String::new(),
        }));
        hub = hub.with_store(Box::new(store));
        if let Loaded::Ok(st) = loaded {
            hub.restore(st);
        }
        hub
    };
    // the last: the computer's own time is earlier than before, as without a battery clock
    for (away, clock, running, says) in [
        (7_000, "10:12", true, "game.clock_went_on"),
        (3_600_000, "20:00", false, "game.clock_stands"),
        (-900_000, "10:05", true, "game.clock_went_on"),
    ] {
        let d = data();
        let mut hub = start_at(&d, 1_000_000);
        let id = hub.connect();
        hub.line(id, "MATCH SET PERIOD 1 CLOCK 10:00 RUN ON", 2_000);
        hub.tick(4_000);
        hub.line(id, "SESSION SAVE s", 4_000);
        hub.tick(7_000);
        // that it goes is nobody's change (#477)
        let st = state(&mut hub, id, 7_000);
        assert_eq!((&st["match"]["clock"], &st["session"]["modified"]), (&json!("10:05"), &json!(false)));
        hub.flush();
        drop(hub);
        let mut hub = start_at(&d, (1_007_000_i64 + away) as u64);
        let id = hub.connect();
        let st = state(&mut hub, id, 0);
        assert_eq!((st["match"]["clock"].as_str(), st["match"]["running"].as_bool()), (Some(clock), Some(running)), "{st}");
        assert!(st["warning"].is_string() && st.to_string().contains(says), "{st}");
        assert_eq!(st["session"]["modified"], false, "{st}");
        hub.tick(3_000);
        let then = state(&mut hub, id, 3_000)["match"]["clock"].clone();
        assert_eq!(
            then,
            match away {
                7_000 => "10:15",
                3_600_000 => "20:00",
                _ => "10:08",
            }
        );
        // one that stands is as it was, without a word
        hub.line(id, "MATCH SET RUN OFF", 3_000);
        hub.flush();
        drop(hub);
        let mut hub = start_at(&d, 9_000_000);
        let id = hub.connect();
        let st = state(&mut hub, id, 0);
        assert_eq!((&st["match"]["clock"], &st["warning"]), (&then, &Value::Null));
        std::fs::remove_dir_all(d).unwrap();
    }
}
