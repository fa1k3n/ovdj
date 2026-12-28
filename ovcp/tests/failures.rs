//! When the sound cannot come out: a sound output missing at the start or lost while running, and a song whose
//! file cannot be played. Every screen is told; nothing is started that the operator did not press, but an AUTO
//! lane skips a song that fails and goes on with the next.
//! Requirements: RP-17, RP-42, RP-60.

use ovcp::automation::Automation;
use ovcp::core::{Audio, ClipInfo, FADE};
use ovcp::hub::{Hub, Id, Out};
use ovcp::line::Addr;
use serde_json::Value;

fn hub() -> Hub {
    let mut core = ovcp::script::standard();
    for (clip, length) in [("goals/a", 100_000), ("pause/p", 60_000), ("break/a", 60_000), ("break/b", 50_000), ("sfx/cheer", 20_000)] {
        core.media.insert(clip.into(), ClipInfo { length, title: None, artist: None, art: None, ..Default::default() });
    }
    Hub::new(core, Automation::boxed())
}

fn lane(channel: u32, layer: u32) -> Addr {
    Addr { channel, layer: Some(layer) }
}

fn send(hub: &mut Hub, id: Id, line: &str, now: u64) -> Vec<String> {
    hub.line(id, line, now).lines.into_iter().map(|(_, l)| l).collect()
}

/// What `who` got, as (event name, its JSON).
fn events(out: &Out, who: Id) -> Vec<(String, Value)> {
    let mine: Vec<&str> = out.lines.iter().filter(|(i, _)| *i == who).map(|(_, l)| l.as_str()).collect();
    mine.chunks(2).filter_map(|p| Some((p[0].strip_prefix("101 ")?.to_string(), serde_json::from_str(p.get(1)?).ok()?))).collect()
}

fn names(out: &Out, who: Id) -> Vec<String> {
    events(out, who).into_iter().map(|(n, _)| n).collect()
}

/// Two screens subscribed to STATE.
fn two_screens(hub: &mut Hub) -> (Id, Id) {
    let (a, b) = (hub.connect(), hub.connect());
    for s in [a, b] {
        assert_eq!(send(hub, s, "SUBSCRIBE STATE", 0)[0], "201 SUBSCRIBE OK");
    }
    (a, b)
}

#[test]
fn a_missing_output_is_told_to_every_screen_and_what_should_sound_starts_when_it_comes() {
    let mut h = hub();
    let (bench, phone) = two_screens(&mut h);
    let out = h.output(1, "missing", Some("No sound output: no device".into()), 0);
    for s in [bench, phone] {
        let ev = events(&out, s);
        assert_eq!(ev.len(), 1, "{ev:?}");
        assert_eq!(ev[0].0, "OUTPUT");
        assert_eq!(ev[0].1["output"], "missing");
        assert_eq!(ev[0].1["error"], "No sound output: no device");
    }
    // The operator presses on: the break music, a goal over it, a cheer on channel 2, paused.
    send(&mut h, bench, "PLAY 1-20 pause/p", 1_000);
    send(&mut h, bench, "PLAY 1-60 goals/a", 2_000);
    send(&mut h, bench, "PLAY 2-10 sfx/cheer", 2_000);
    send(&mut h, bench, "PAUSE 2-10", 3_000);
    let info: Value = serde_json::from_str(&send(&mut h, phone, "INFO 1", 3_000)[1]).unwrap();
    assert_eq!(info["output"], serde_json::json!({"state": "missing", "error": "No sound output: no device"}));

    // The device is found: the goal song starts where the clock says it is; the covered break music stays silent.
    let out = h.output(1, "ok", None, 10_000);
    assert_eq!(names(&out, phone), ["OUTPUT"]);
    assert_eq!(out.audio, [Audio::Start { lane: lane(1, 60), clip: "goals/a".into(), from: 8_000, fade_in: FADE }]);
    // Channel 2's paused cheer comes back paused.
    let out = h.output(2, "ok", None, 10_000);
    assert_eq!(
        out.audio,
        [Audio::Start { lane: lane(2, 10), clip: "sfx/cheer".into(), from: 1_000, fade_in: 0 }, Audio::Pause { lane: lane(2, 10), fade: 0 }]
    );
    // The same news twice is no news, and replays nothing.
    let out = h.output(1, "ok", None, 11_000);
    assert!(names(&out, phone).is_empty() && out.audio.is_empty(), "{:?}", out.lines);
}

#[test]
fn a_lost_output_keeps_the_clock_and_its_return_picks_up_where_the_songs_are() {
    let mut h = hub();
    let (bench, phone) = two_screens(&mut h);
    h.output(1, "ok", None, 0);
    send(&mut h, bench, "PLAY 1-20 pause/p", 0);
    let out = h.output(1, "lost", Some("The sound output stopped: unplugged".into()), 5_000);
    for s in [bench, phone] {
        assert_eq!(events(&out, s)[0].1["output"], "lost");
    }
    assert!(out.audio.is_empty(), "nothing to play on while it is gone");
    // The lane still plays by the clock, so every screen shows where the song is.
    let info: Value = serde_json::from_str(&send(&mut h, phone, "INFO 1-20", 7_000)[1]).unwrap();
    assert_eq!(info["foreground"]["position"], 7_000);
    let out = h.output(1, "ok", None, 9_000);
    assert_eq!(out.audio, [Audio::Start { lane: lane(1, 20), clip: "pause/p".into(), from: 9_000, fade_in: FADE }]);
    let st: Value = serde_json::from_str(&send(&mut h, phone, "SUBSCRIBE", 9_000)[1]).unwrap();
    assert_eq!(st["channels"]["1"]["output"], serde_json::json!({"state": "ok", "error": null}));
}

#[test]
fn a_song_that_cannot_be_played_ends_failed_and_an_auto_lane_goes_on_with_the_next() {
    let mut h = hub();
    let (bench, phone) = two_screens(&mut h);
    // Break music (1-20) is an AUTO lane.
    send(&mut h, bench, "LOADBG 1-20 break/a", 0);
    send(&mut h, bench, "LOADBG 1-20 break/b", 0);
    send(&mut h, bench, "PLAY 1-20", 0);
    // The audio engine cannot open break/a (a missing or undecodable file): it is skipped, break/b starts.
    let out = h.failed(lane(1, 20), 300);
    for s in [bench, phone] {
        let ev = events(&out, s);
        assert_eq!(ev[0].0, "END", "{ev:?}");
        assert_eq!(ev[0].1["reason"], "FAILED");
        assert_eq!(ev[0].1["clip"], "break/a");
    }
    assert!(out.audio.iter().any(|a| matches!(a, Audio::Start { clip, .. } if clip == "break/b")), "{:?}", out.audio);
    // On an AUTO OFF lane a failure only cues the next: nothing starts by itself.
    send(&mut h, bench, "LOADBG 1-60 goals/a", 300);
    send(&mut h, bench, "LOADBG 1-60 pause/p", 300);
    send(&mut h, bench, "PLAY 1-60", 300);
    let out = h.failed(lane(1, 60), 400);
    assert_eq!(events(&out, phone)[0].1["reason"], "FAILED");
    assert!(!out.audio.iter().any(|a| matches!(a, Audio::Start { lane: l, .. } if *l == lane(1, 60))), "{:?}", out.audio);
    let info: Value = serde_json::from_str(&send(&mut h, phone, "INFO 1-60", 500)[1]).unwrap();
    assert_eq!(info["foreground"], Value::Null);
    assert_eq!(info["background"]["clip"], "pause/p");
}
