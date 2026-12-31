//! The login as it is kept. On a computer of one's own it is a file for its user alone (SP-04). A box is lent out (#733): there it is
//! kept only when its owner asks for it, and then sealed with a key made from the token of the device that logged in. The box has
//! no more than a hash of that token, so whoever takes its card cannot open the login.

use std::path::Path;

use ring::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, NONCE_LEN, Nonce, UnboundKey};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};

use crate::Key;

const FILE: &str = "web-login.json";
const SEALED: &str = "kept-login.json";

/// The login, kept in DATA/spotify/web-login.json (readable by the owner only).
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Saved {
    pub client_id: String,
    pub refresh: String,
    #[serde(default)]
    pub user: Option<String>,
}

/// Never the token itself, wherever it is printed.
impl std::fmt::Debug for Saved {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Saved(…)")
    }
}

#[derive(Serialize, Deserialize)]
struct Sealed {
    /// The device that can open it, and with which of its tokens ([`Key::token`]).
    device: String,
    token: String,
    nonce: Vec<u8>,
    login: Vec<u8>,
}

fn write(dir: &Path, file: &str, text: &str) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(file);
    ovdj_store::write_atomic(&path, text.as_bytes(), false)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

// only the player in a browser logs in with it
#[cfg(any(feature = "browser", test))]
pub fn load(dir: &Path) -> Option<Saved> {
    serde_json::from_str(&std::fs::read_to_string(dir.join(FILE)).ok()?).ok()
}

pub fn save(dir: &Path, s: &Saved) -> std::io::Result<()> {
    write(dir, FILE, &serde_json::to_string_pretty(s)?)
}

/// Both of them.
pub fn forget(dir: &Path) {
    for f in [FILE, SEALED] {
        let _ = std::fs::remove_file(dir.join(f));
    }
}

fn cipher(key: &Key) -> LessSafeKey {
    LessSafeKey::new(UnboundKey::new(&CHACHA20_POLY1305, &key.secret).expect("32 bytes"))
}

pub fn seal(dir: &Path, device: &str, key: &Key, s: &Saved) -> std::io::Result<()> {
    let odd = |_| std::io::Error::other("the login cannot be encrypted");
    let mut nonce = [0u8; NONCE_LEN];
    SystemRandom::new().fill(&mut nonce).map_err(odd)?;
    let mut login = serde_json::to_vec(s)?;
    cipher(key).seal_in_place_append_tag(Nonce::assume_unique_for_key(nonce), Aad::from(device), &mut login).map_err(odd)?;
    write(dir, SEALED, &serde_json::to_string(&Sealed { device: device.into(), token: key.token.clone(), nonce: nonce.into(), login })?)
}

fn sealed(dir: &Path) -> Option<Sealed> {
    serde_json::from_str(&std::fs::read_to_string(dir.join(SEALED)).ok()?).ok()
}

/// The device whose login is kept here, and the token of its that it was kept with.
pub fn sealed_for(dir: &Path) -> Option<(String, String)> {
    sealed(dir).map(|s| (s.device, s.token))
}

/// None: the key is not the one, or the file is damaged.
pub fn unseal(dir: &Path, key: &Key) -> Option<Saved> {
    let Sealed { device, nonce, mut login, .. } = sealed(dir)?;
    let nonce = Nonce::try_assume_unique_for_key(&nonce).ok()?;
    let open = cipher(key).open_in_place(nonce, Aad::from(device.as_str()), &mut login).ok()?;
    serde_json::from_slice(open).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Requirements: SP-04, SP-23.
    #[test]
    fn a_login_is_kept_plain_at_home_and_sealed_on_a_box() {
        let dir = std::env::temp_dir().join(format!("ovdj-test-login-{}", std::process::id()));
        let s = Saved { client_id: "c".into(), refresh: "secret-refresh".into(), user: Some("Robin".into()) };
        save(&dir, &s).unwrap();
        assert_eq!(load(&dir), Some(s.clone()));
        forget(&dir);
        assert_eq!(load(&dir), None);

        let key = |n: u8| Key { secret: [n; 32], token: format!("token {n}") };
        let (key, other) = (key(7), key(8));
        seal(&dir, "Bench tablet", &key, &s).unwrap();
        let text = std::fs::read_to_string(dir.join(SEALED)).unwrap();
        assert!(!text.contains("secret") && !text.contains("Robin"), "{text}");
        assert_eq!(sealed_for(&dir), Some(("Bench tablet".into(), "token 7".into())));
        assert_eq!(unseal(&dir, &key), Some(s.clone()));
        assert_eq!(unseal(&dir, &other), None, "another device's key");
        // the same login is never the same file
        seal(&dir, "Bench tablet", &key, &s).unwrap();
        assert_ne!(std::fs::read_to_string(dir.join(SEALED)).unwrap(), text);
        // a file given to another device does not open
        let moved = text.replace("Bench tablet", "Hall phone");
        std::fs::write(dir.join(SEALED), moved).unwrap();
        assert_eq!(unseal(&dir, &key), None);
        std::fs::write(dir.join(SEALED), "{}").unwrap();
        assert_eq!((sealed_for(&dir), unseal(&dir, &key)), (None, None));
        assert!(!format!("{s:?} {key:?}").contains("secret") && !format!("{key:?}").contains('7'), "not in a log");
        forget(&dir);
        assert!(!dir.join(SEALED).exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
