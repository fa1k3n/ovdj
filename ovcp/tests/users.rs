//! Users through the hub, as a computer's connection has them (#925).

use ovcp::automation::Automation;
use ovcp::hub::{Done, Hub, JobOp, Out};
use ovcp::pair::{Hashed, Pairing};
use ovcp::words::Vitals;
use ovdj_names::msg;
use serde_json::Value;

fn lines(out: &Out) -> Vec<&str> {
    out.lines.iter().map(|(_, l)| l.as_str()).collect()
}

fn desk(h: &mut Hub, from: &str) -> u64 {
    h.connect_by(false, true, true, from)
}

/// A line whose password takes a while to look at, and what came of it.
fn slow(h: &mut Hub, id: u64, line: &str, done: Done) -> Out {
    let mut out = h.line(id, line, 0);
    assert_eq!(out.jobs.len(), 1, "{line}: {:?}", lines(&out));
    h.spotify_done(out.jobs.remove(0), done, 0)
}

fn hashed(s: &str) -> Done {
    Done::Hashed(Hashed { rounds: 1, salt: "00".into(), hash: s.into() })
}

/// A box, its Admin, a DJ and a Volunteer.
fn boxed() -> (Hub, u64) {
    let mut h = Hub::new(ovcp::script::standard(), Automation::boxed()).with_pairing(Pairing::fixed().by_way());
    let admin = desk(&mut h, "");
    let pin = h.pin(0).0.unwrap();
    h.line(admin, &format!("PAIR {pin} Laptop"), 0);
    slow(&mut h, admin, "PASSWORD puck-4-night", hashed("11"));
    for (user, role) in [("Dana", "DJ"), ("Vera", "VOLUNTEER")] {
        slow(&mut h, admin, &format!("USER ADD {user} {role} {user}-4-night"), hashed(user));
    }
    (h, admin)
}

/// Whoever logs in where a DJ was hears no more than their own role may.
/// Requirements: RP-247.
#[test]
fn who_logs_in_after_a_dj_gets_no_health() {
    let (mut h, _) = boxed();
    let id = desk(&mut h, "10.42.0.7");
    slow(&mut h, id, "PAIR PASSWORD Dana-4-night Booth USER Dana", Done::Ok);
    let told = |h: &mut Hub, now| h.vitals(&Vitals::default(), now).lines.iter().any(|(i, l)| *i == id && l.starts_with("101 HEALTH"));
    h.line(id, "SUBSCRIBE STATE HEALTH", 0);
    assert!(told(&mut h, 10_000));
    // what an Admin or a DJ was answered here is not told to the next one either
    let asked = lines(&h.line(id, "REQ 8 SUBSCRIBE HEALTH", 11_000))[0].to_string();
    assert!(asked.starts_with("RES 8 201"), "{asked}");
    let out = slow(&mut h, id, "PAIR PASSWORD Vera-4-night Booth USER Vera", Done::Ok);
    let v: Value = serde_json::from_str(lines(&out)[1]).unwrap();
    assert_eq!(v["role"], "volunteer");
    assert!(!told(&mut h, 20_000));
    assert!(lines(&h.line(id, "REQ 8 SUBSCRIBE HEALTH", 21_000))[0].starts_with("RES 8 403"));
}

/// What the log says of the connections that end with a login.
/// Requirements: RP-246, RP-247.
#[test]
fn a_connection_that_ends_with_its_login_says_why() {
    let (mut h, admin) = boxed();
    for (line, done, why) in [
        ("USER LOGOUT Vera", None, "its user was logged out"),
        ("USER PASSWORD Vera other-4-night", Some(hashed("other")), "there is another password, or none"),
        ("USER REMOVE Vera", None, "its user was logged out"),
    ] {
        let id = desk(&mut h, "10.42.0.7");
        slow(&mut h, id, "PAIR PASSWORD Vera-4-night Stand USER Vera", Done::Ok);
        let out = match done {
            Some(done) => slow(&mut h, admin, line, done),
            None => h.line(admin, line, 0),
        };
        assert_eq!(out.close, [(id, why)], "{line}");
    }
}

/// Requirements: RP-239, RP-247.
#[test]
fn an_old_password_that_is_right_does_not_hide_guesses_at_the_engines() {
    let (mut h, _) = boxed();
    let vera = desk(&mut h, "10.42.0.7");
    slow(&mut h, vera, "PAIR PASSWORD Vera-4-night Stand USER Vera", Done::Ok);
    let guesses = (0..20).take_while(|i| {
        let other = desk(&mut h, "10.42.0.7");
        let mut out = h.line(other, &format!("PAIR PASSWORD guess-{i}-night X"), 0);
        let Some(job) = out.jobs.pop() else { return false };
        assert!(matches!(job.op, JobOp::Password(_)));
        h.spotify_done(job, Done::Refused(403), 0);
        h.disconnect(other);
        // the old one is right, and the new one will not do
        if let Some(job) = h.line(vera, "USER PASSWORD Vera password1 Vera-4-night", 0).jobs.pop() {
            h.spotify_done(job, Done::Because(403, msg!("refused.password_length")), 0);
        }
        true
    });
    assert_eq!(guesses.count(), 5);
}

/// Requirements: RP-247.
#[test]
fn two_users_do_not_look_the_same_by_a_space() {
    let (mut h, admin) = boxed();
    for name in ["Vera ", " Vera", " ", "Vera\u{200b}"] {
        let out = h.line(admin, &format!("USER ADD \"{name}\" DJ puck-4-night"), 0);
        assert_eq!(lines(&out), ["403 USER ERROR a name has 1 to 60 characters, and no space first or last"], "{name:?}");
    }
}
