//! The slow work on the engine's password (#763), away from the hub, so that no song waits for it: whoever takes the box's card can try few
//! passwords a second against what is kept of it. The hub counts the wrong ones, and pairs; here nothing is remembered.

use std::io::Write;
use std::num::NonZeroU32;
use std::process::{Command, Stdio};
use std::sync::Arc;

use ovdj_names::msg;
use ring::pbkdf2;

use crate::door::{Done, JobOp};
use crate::handle::Shared;
use crate::words::Hashed;

/// As OWASP has it for PBKDF2 with SHA-256; it takes a Raspberry Pi 4 about a second.
const ROUNDS: u32 = 600_000;

/// What the password of a user that there is not is compared with: it takes as long, and nothing is it.
pub fn nobodys() -> Hashed {
    Hashed { rounds: ROUNDS, salt: "00".repeat(16), hash: "00".repeat(32) }
}

/// Does the hub's work on passwords.
pub fn attach(s: &Shared) {
    let shared = s.clone();
    s.set_passwords(Arc::new(move |job| {
        let s = shared.clone();
        tokio::spawn(async move {
            let op = job.op.clone();
            let done = tokio::task::spawn_blocking(move || work(op)).await.unwrap_or(Done::Refused(500));
            s.act(|hub, now| hub.spotify_done(job, done, now)).await;
        });
    }));
}

fn work(op: JobOp) -> Done {
    match op {
        JobOp::Password(t) if is(&t.password.0, &t.against) => Done::Ok,
        JobOp::Password(_) => Done::Refused(403),
        JobOp::NewPassword(n) if n.old.as_ref().is_some_and(|(old, against)| !is(&old.0, against)) => Done::Refused(403),
        JobOp::NewPassword(n) if guessed(&n.new.0) => Done::Because(403, msg!("refused.password_guessed")),
        JobOp::NewPassword(n) => {
            let mut salt = [0; 16];
            getrandom::fill(&mut salt).expect("random bytes from the system");
            Done::Hashed(hash(&n.new.0, &salt, ROUNDS))
        }
        _ => Done::Refused(501),
    }
}

fn hash(password: &str, salt: &[u8], rounds: u32) -> Hashed {
    let mut out = [0; 32];
    pbkdf2::derive(pbkdf2::PBKDF2_HMAC_SHA256, NonZeroU32::new(rounds).unwrap_or(NonZeroU32::MIN), salt, password.as_bytes(), &mut out);
    Hashed { rounds, salt: hex(salt), hash: hex(&out) }
}

fn is(password: &str, kept: &Hashed) -> bool {
    let (Some(rounds), Some(salt), Some(hash)) = (NonZeroU32::new(kept.rounds), bytes(&kept.salt), bytes(&kept.hash)) else { return false };
    pbkdf2::verify(pbkdf2::PBKDF2_HMAC_SHA256, rounds, &salt, password.as_bytes(), &hash).is_ok()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|b| format!("{b:02x}")).collect()
}

fn bytes(hex: &str) -> Option<Vec<u8>> {
    hex.as_bytes().chunks(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).ok()?, 16).ok()).collect()
}

/// One that everybody tries first, as `ovdj-kit` asks it of the Wi-Fi's password (#668). Where the word list is not there, any will do.
fn guessed(password: &str) -> bool {
    let run = || {
        let mut c =
            Command::new("cracklib-check").env("LC_ALL", "C").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
        c.stdin.take()?.write_all(format!("{password}\n").as_bytes()).ok()?;
        c.wait_with_output().ok()
    };
    run().is_some_and(|o| o.status.success() && refuses(String::from_utf8_lossy(&o.stdout).trim_end()))
}

fn refuses(said: &str) -> bool {
    !said.is_empty() && !said.ends_with(": OK") && !said.ends_with(": error loading dictionary")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: RP-239.
    #[test]
    fn a_password_is_kept_as_a_salted_hash_and_only_the_same_one_is_right() {
        // of "password", "salt" and 2 rounds, as published for PBKDF2-HMAC-SHA256
        let h = hash("password", b"salt", 2);
        assert_eq!(h.hash, "ae4d0c95af6b46d32d0adff928f06dd02a303f8ef3c251dfd6e2d85a95474c43");
        assert!(is("password", &h) && !is("Password", &h) && !is("", &h));
        assert_ne!(hash("password", b"tlas", 2).hash, h.hash);
        for bad in [Hashed { rounds: 0, ..h.clone() }, Hashed { salt: "x".into(), ..h.clone() }, Hashed { hash: "å".into(), ..h }] {
            assert!(!is("password", &bad), "a damaged file lets nobody in");
        }
    }

    /// Requirements: RP-239.
    #[test]
    fn a_user_that_there_is_not_takes_as_long_and_has_no_password() {
        assert_eq!(nobodys().rounds, ROUNDS);
        assert!(!is("", &nobodys()) && !is("password", &nobodys()));
    }

    /// Requirements: RP-239.
    #[test]
    fn what_the_word_list_says_is_understood() {
        assert!(refuses("password: it is based on a dictionary word") && refuses("a: OK: it is too short"));
        assert!(!refuses("puck-4-night: OK") && !refuses("") && !refuses("x: error loading dictionary"));
    }
}
