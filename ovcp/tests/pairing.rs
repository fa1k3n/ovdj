//! Pairing through the hub, as a device's connection has it (#1024).

use ovcp::automation::Automation;
use ovcp::hub::{Done, Hub, Out, REMEMBER_MS};
use ovcp::pair::{Hashed, Pairing};
use serde_json::Value;

/// A box and its Admin, a laptop on the encrypted port, with the laptop's token.
fn boxed() -> (Hub, u64, String) {
    let mut h = Hub::new(ovcp::script::standard(), Automation::boxed()).with_pairing(Pairing::fixed().by_way());
    let id = h.connect_by(false, true, true, "");
    let pin = h.pin(0).0.unwrap();
    let token = json(&h.line(id, &format!("PAIR {pin} Laptop"), 0))["token"].as_str().unwrap().to_string();
    (h, id, token)
}

fn lines(out: &Out) -> Vec<&str> {
    out.lines.iter().map(|(_, l)| l.as_str()).collect()
}

fn json(out: &Out) -> Value {
    serde_json::from_str(lines(out)[1]).unwrap()
}

fn phone(h: &mut Hub, from: &str) -> u64 {
    h.connect_by(false, true, false, from)
}

fn pin_for(h: &mut Hub, admin: u64, role: &str) -> String {
    json(&h.line(admin, &format!("PAIR ROLE {role}"), 0))["pin"].as_str().unwrap().into()
}

/// The connection ends before the answer is there: the PIN is spent, and the device asks again.
/// Requirements: RP-245.
#[test]
fn a_device_that_did_not_hear_that_it_was_paired_is_told_again() {
    let (mut h, laptop, _) = boxed();
    for role in ["VIEWER", "VOLUNTEER", "DJ"] {
        let pin = pin_for(&mut h, laptop, role);
        let line = format!("REQ w9-{role} PAIR {pin} {role}-phone");
        let first = phone(&mut h, "10.42.0.7");
        let was = h.line(first, &line, 0);
        let token = json(&was)["token"].as_str().unwrap().to_string();
        h.disconnect(first);
        // from elsewhere, with another REQ or for another name it is a PIN that is spent, as ever
        for (from, line) in [("10.42.0.8", line.clone()), ("10.42.0.7", line.replace("w9", "w8")), ("10.42.0.7", line.replace("-phone", "-tablet"))] {
            let id = phone(&mut h, from);
            assert!(lines(&h.line(id, &line, 1))[0].contains(" 403 PAIR ERROR"), "{line}");
            assert!(!h.let_in(id));
            h.disconnect(id);
        }
        let near = phone(&mut h, "10.42.0.7");
        let out = h.line(near, &line, REMEMBER_MS - 1);
        assert_eq!(lines(&out), lines(&was), "{role}");
        assert!(h.let_in(near));
        let list = h.line(laptop, "PAIRED", 1);
        assert_eq!(lines(&list).iter().filter(|l| l.contains(&format!("{role}-phone"))).count(), 1, "it is paired once");
        // and its token is good on the next connection
        let next = phone(&mut h, "10.42.0.7");
        assert_eq!(json(&h.line(next, &format!("HELLO 0.1 {role}-phone TOKEN {token}"), REMEMBER_MS - 1))["role"], role.to_lowercase());
    }
}

/// Requirements: RP-245.
#[test]
fn a_pairing_is_told_again_for_a_minute_and_not_when_it_is_forgotten() {
    for forgotten in [false, true] {
        let (mut h, laptop, _) = boxed();
        let line = format!("REQ a PAIR {} Phone", pin_for(&mut h, laptop, "DJ"));
        let first = phone(&mut h, "10.42.0.7");
        h.line(first, &line, 0);
        h.disconnect(first);
        if forgotten {
            h.line(laptop, "UNPAIR Phone", 1);
        }
        let again = phone(&mut h, "10.42.0.7");
        let out = h.line(again, &line, if forgotten { 2 } else { REMEMBER_MS });
        assert!(lines(&out)[0].contains(" 403 PAIR ERROR") && !h.let_in(again), "{forgotten}");
    }
}

/// What the log says of a connection that is closed here; what it says of the others is in `setup.rs`.
/// Requirements: RP-246.
#[test]
fn a_connection_is_closed_for_a_reason() {
    let (mut h, laptop, token) = boxed();
    let hello = format!("HELLO 0.1 Laptop TOKEN {token}");
    h.line(laptop, &hello, 0);
    let again = h.connect_by(false, true, true, "");
    assert_eq!(h.line(again, &hello, 0).close, [(laptop, "the same device has come again on another connection")]);
    let pin = pin_for(&mut h, again, "VIEWER");
    let phone = phone(&mut h, "");
    h.line(phone, &format!("PAIR {pin} Phone"), 0);
    assert_eq!(h.line(again, "UNPAIR Phone", 0).close, [(phone, "its device was forgotten")]);
    // the laptop is set up anew, and pairs by the password under its old name
    let mut out = h.line(again, "PASSWORD puck-4-night", 0);
    h.spotify_done(out.jobs.remove(0), Done::Hashed(Hashed { rounds: 1, salt: "00".into(), hash: "11".into() }), 0);
    let anew = h.connect_by(false, true, true, "");
    let mut out = h.line(anew, "PAIR PASSWORD puck-4-night Laptop", 0);
    assert_eq!(h.spotify_done(out.jobs.remove(0), Done::Ok, 0).close, [(again, "its device has paired anew")]);
    assert_eq!(h.line(anew, "BYE", 0).close, [(anew, "it said BYE")]);
}
