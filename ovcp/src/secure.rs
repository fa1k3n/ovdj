//! What is encrypted on a box (#664, docs/decisions): its own key and certificate, and where plain text is still taken.
//!
//! `OVDJ_SECURE` in the engine's environment turns it on, as the kit's package does: `tcp=0.0.0.0:5273,web=0.0.0.0:443,plain=10.42.0.1/24`.
//! OVCP is then on the port `tcp` over TLS, and the web screen, `/sound` and `/update` on `web` over HTTPS. Plain text is taken only from the
//! computer itself, and on the network `plain`: the box's own Wi-Fi, which WPA2 covers. Without it nothing changes.
//!
//! The certificate is the box's own, so a browser warns of it. OV DJ Desktop remembers its key instead, which stays the same for as long as
//! the file does: the certificate is made anew before it runs out, as Apple's devices take none that is made for longer than 825 days.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use rcgen::{CertificateParams, DnType, ExtendedKeyUsagePurpose, KeyPair, KeyUsagePurpose, PublicKeyData, SanType};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio_rustls::TlsAcceptor;

/// The key and the certificate, in the data folder. Only for its owner to read.
pub const FILE: &str = "ovcp-secure.json";
/// How long a certificate is made for, and how long before its end the next one is.
const DAYS: u64 = 820;
const BEFORE: u64 = 180;
const DAY: u64 = 24 * 60 * 60;

/// What `OVDJ_SECURE` says.
#[derive(Clone, Debug, PartialEq)]
pub struct Setup {
    pub tcp: SocketAddr,
    pub web: SocketAddr,
    pub plain: Option<Own>,
}

/// The box's own network: its address there, and how many bits of it are the network's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Own {
    pub address: Ipv4Addr,
    pub bits: u32,
}

impl Own {
    /// A connection to the box's address there, from a computer that is there too. Both, as somebody on another network may know the way to
    /// that address; and what is answered goes to the box's own network, so nobody there can say that they are here.
    pub fn has(&self, local: IpAddr, peer: IpAddr) -> bool {
        let IpAddr::V4(peer) = peer.to_canonical() else { return false };
        let of = |a: Ipv4Addr| u32::from(a).checked_shr(32 - self.bits).unwrap_or(0);
        local.to_canonical() == self.address && of(peer) == of(self.address)
    }
}

impl std::str::FromStr for Setup {
    type Err = String;

    fn from_str(s: &str) -> Result<Setup, String> {
        let (mut tcp, mut web, mut plain) = (None, None, None);
        for part in s.split(',') {
            let bad = || format!("{part:?} is not understood");
            let (word, value) = part.trim().split_once('=').ok_or_else(bad)?;
            match word {
                "tcp" => tcp = Some(value.parse().map_err(|_| bad())?),
                "web" => web = Some(value.parse().map_err(|_| bad())?),
                "plain" => {
                    let (address, bits) = value.split_once('/').ok_or_else(bad)?;
                    let bits = bits.parse().ok().filter(|b| (8..=32).contains(b)).ok_or_else(bad)?;
                    plain = Some(Own { address: address.parse().map_err(|_| bad())?, bits });
                }
                _ => return Err(bad()),
            }
        }
        Ok(Setup { tcp: tcp.ok_or("no tcp=")?, web: web.ok_or("no web=")?, plain })
    }
}

#[derive(Serialize, Deserialize)]
struct Kept {
    version: u32,
    /// PEM.
    key: String,
    certificate: String,
    names: Vec<String>,
    /// Unix seconds.
    from: u64,
    until: u64,
}

/// The box's key and certificate, ready for use.
#[derive(Clone)]
pub struct Identity {
    pub acceptor: TlsAcceptor,
    /// SHA-256 of its public key: what OV DJ Desktop remembers.
    pub key: String,
}

impl Identity {
    /// The one in `data`, made at the first start. A certificate that has soon run out, or is for other names, is made anew with the same key.
    /// What cannot be read is made anew, and what cannot be written is used all the same: a full card or a damaged file must not stop the music.
    pub fn open(data: &Path, names: &[String], own: Option<Own>, now: u64) -> Result<Identity, String> {
        let file = data.join(FILE);
        let kept = match ovdj_store::load::<Kept>(&file) {
            ovdj_store::Loaded::Ok(k) | ovdj_store::Loaded::Recovered(k, _) => Some(k),
            ovdj_store::Loaded::Missing => None,
            ovdj_store::Loaded::Broken(why) => {
                eprintln!("the box's key cannot be read ({why})");
                None
            }
        };
        // a name that a certificate cannot have is left out
        let fits = |n: &String| n.parse::<IpAddr>().is_ok() || rcgen::string::Ia5String::try_from(n.as_str()).is_ok();
        let mut all: Vec<String> = ["ovdj.local".to_string()]
            .into_iter()
            .chain(names.iter().filter(|n| fits(n)).cloned())
            .chain(own.map(|o| o.address.to_string()))
            .collect();
        all.sort();
        all.dedup();
        // One that is not good yet is no reason: then it is the clock that is behind, as a box's is at each start until it has asked the
        // internet, and a phone warns again of every new one (#834).
        if let Some(k) = kept.as_ref().filter(|k| k.names == all && now + BEFORE * DAY < k.until) {
            match Identity::of(k) {
                Ok(it) => return Ok(it),
                Err(e) => eprintln!("{e}"),
            }
        }
        let before = kept.and_then(|k| KeyPair::from_pem(&k.key).ok());
        if before.is_none() {
            eprintln!("a new key of the box's own: an OV DJ Desktop that was paired before asks whether it is the same box");
        }
        let k = make(before, all, now).map_err(|e| format!("the box's certificate: {e}"))?;
        eprintln!("a new certificate of the box's own, for {}", k.names.join(", "));
        let json = serde_json::to_vec_pretty(&k).expect("a certificate as JSON");
        if let Err(e) = ovdj_store::write_private(&file, &json) {
            eprintln!("cannot save {}: {e}. It is used until OV DJ Engine stops, and made again at the next start", file.display());
        }
        Identity::of(&k)
    }

    fn of(kept: &Kept) -> Result<Identity, String> {
        let key = KeyPair::from_pem(&kept.key).map_err(|e| format!("the box's key: {e}"))?;
        let certificate = pem(&kept.certificate).ok_or("the box's certificate cannot be read")?;
        let private = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der()));
        // TLS 1.2 and 1.3, and no early data, which could be sent again by whoever recorded it
        // ring, which the engine has already for what it fetches. It is marked as old only for having nothing against quantum computers yet
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .and_then(|b| b.with_no_client_auth().with_single_cert(vec![certificate], private))
            .map_err(|e| format!("the box's certificate: {e}"))?;
        assert_eq!(config.max_early_data_size, 0);
        Ok(Identity { acceptor: TlsAcceptor::from(Arc::new(config)), key: hex(&key.subject_public_key_info()) })
    }
}

fn make(key: Option<KeyPair>, names: Vec<String>, now: u64) -> Result<Kept, rcgen::Error> {
    let key = key.map_or_else(KeyPair::generate, Ok)?;
    let mut p = CertificateParams::default();
    p.distinguished_name.push(DnType::CommonName, "OV DJ");
    for n in &names {
        p.subject_alt_names.push(match n.parse() {
            Ok(ip) => SanType::IpAddress(ip),
            Err(_) => SanType::DnsName(n.as_str().try_into()?),
        });
    }
    p.key_usages = vec![KeyUsagePurpose::DigitalSignature];
    p.extended_key_usages = vec![ExtendedKeyUsagePurpose::ServerAuth];
    // a day back, as clocks differ
    let (from, until) = (now.saturating_sub(DAY), now + (DAYS - 1) * DAY);
    let date = |s: u64| {
        let d = chrono::DateTime::from_timestamp(s as i64, 0).unwrap_or_default().date_naive();
        use chrono::Datelike;
        rcgen::date_time_ymd(d.year(), d.month() as u8, d.day() as u8)
    };
    (p.not_before, p.not_after) = (date(from), date(until));
    let certificate = p.self_signed(&key)?.pem();
    Ok(Kept { version: 1, key: key.serialize_pem(), certificate, names, from, until })
}

fn pem(text: &str) -> Option<CertificateDer<'static>> {
    use rustls::pki_types::pem::PemObject;
    CertificateDer::from_pem_slice(text.as_bytes()).ok()
}

fn hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// How long a device may take to agree on the encryption.
pub(crate) const HANDSHAKE: Duration = Duration::from_secs(10);

/// The host name of `host[:port]` (an IPv6 address keeps its brackets).
pub(crate) fn hostname(authority: &str) -> &str {
    if authority.starts_with('[') {
        return authority.split_inclusive(']').next().unwrap_or(authority);
    }
    authority.rsplit_once(':').map_or(authority, |(h, _)| h)
}

/// Where the encrypted page is, for a browser that came to `here`: at that address. IPv6 has some that mean nothing in a link; then it is by
/// the name that it asked for, if that is this computer's.
pub(crate) fn at_encrypted(here: Option<IpAddr>, host: Option<&str>, names: &[String], port: u16) -> String {
    let here = here.filter(IpAddr::is_ipv4).map(|h| h.to_string());
    let name = host.map(|h| hostname(h).to_ascii_lowercase()).filter(|h| names.contains(h) || h.parse::<Ipv4Addr>().is_ok());
    let name = here.or(name).unwrap_or_else(|| "ovdj.local".into());
    if port == 443 { format!("https://{name}/") } else { format!("https://{name}:{port}/") }
}

/// What a browser gets that asks for something without encryption where it is needed. It says so and leads to `at`, the encrypted page; it asks
/// for nothing. In the browser's language, as OV DJ Web has nothing to say here yet. `spoiled`: it came by a pairing link, whose code is good
/// no more (#764).
pub(crate) fn only_encrypted(at: &str, language: Option<&str>, spoiled: bool) -> String {
    let sv = language.is_some_and(|l| l.split(',').next().is_some_and(|l| l.trim().to_ascii_lowercase().starts_with("sv")));
    let e = ovdj_names::ENGINE;
    let (lang, title, why, warns, open, own) = if sv {
        (
            "sv",
            "Öppna OV DJ krypterat",
            format!("{e} är på ett nät som är någon annans. Därför skickas allt krypterat här."),
            format!(
                "Webbläsaren varnar första gången, för att {e} har gjort sitt certifikat själv. Välj att visa mer, och att gå vidare till sidan."
            ),
            "Öppna",
            format!("Går det inte: låt {e} göra sitt eget wifi, anslut telefonen till det och öppna http://ovdj.local där."),
        )
    } else {
        (
            "en",
            "Open OV DJ encrypted",
            format!("{e} is on somebody else's network, so everything is sent encrypted here."),
            format!("The browser warns the first time, as {e} made its certificate itself. Choose to see more, and to go on to the page."),
            "Open",
            format!("If that does not work: let {e} make its own Wi-Fi, join that with the phone, and open http://ovdj.local there."),
        )
    };
    let link = match (spoiled, sv) {
        (false, _) => String::new(),
        (true, true) => {
            format!("<p><b>QR-koden gäller inte längre</b>, för att telefonen inte var på {e}s eget wifi. Anslut till det, och be om en ny kod.</p>")
        }
        (true, false) => {
            format!("<p><b>The QR code no longer works</b>, as the phone was not on {e}'s own Wi-Fi. Join that, and ask for a new code.</p>")
        }
    };
    format!(
        "<!DOCTYPE html>\n<html lang=\"{lang}\"><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{title}</title>\n\
         <style>body{{background:#14181d;color:#c9d1d9;font:18px/1.5 system-ui,sans-serif;max-width:30em;margin:12vh auto;padding:0 24px}}\
         h1{{font-size:26px;color:#fff}}a{{display:inline-block;margin:12px 0;padding:14px 28px;border-radius:10px;background:#3d6a8f;color:#fff;\
         text-decoration:none;font-weight:600}}p.own{{color:#8b949e}}</style>\n\
         <h1>{title}</h1>{link}<p>{why}</p><p>{warns}</p><p><a href=\"{at}\">{open} {at}</a></p><p class=\"own\">{own}</p></html>\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_798_700_000;

    /// Requirements: RP-232.
    #[test]
    fn the_setup_is_read_and_a_wrong_one_is_told() {
        let s: Setup = "tcp=0.0.0.0:5273,web=0.0.0.0:443,plain=10.42.0.1/24".parse().unwrap();
        assert_eq!((s.tcp.port(), s.web.port()), (5273, 443));
        assert_eq!(s.plain, Some(Own { address: Ipv4Addr::new(10, 42, 0, 1), bits: 24 }));
        for bad in [
            "",
            "tcp=0.0.0.0:5273",
            "tcp=x,web=0.0.0.0:443",
            "tcp=0.0.0.0:1,web=0.0.0.0:2,plain=10.42.0.1",
            "tcp=0.0.0.0:1,web=0.0.0.0:2,plain=10.42.0.1/0",
        ] {
            assert!(bad.parse::<Setup>().is_err(), "{bad}");
        }
    }

    /// Requirements: RP-232.
    #[test]
    fn plain_text_is_for_the_boxs_own_network_alone() {
        let own = Own { address: Ipv4Addr::new(10, 42, 0, 1), bits: 24 };
        let has = |local: &str, peer: &str| own.has(local.parse().unwrap(), peer.parse().unwrap());
        assert!(has("10.42.0.1", "10.42.0.77") && has("::ffff:10.42.0.1", "::ffff:10.42.0.77"));
        assert!(!has("192.168.1.9", "192.168.1.20"), "the venue's network");
        assert!(!has("10.42.0.1", "192.168.1.20"), "the venue's network, by the box's own address");
        assert!(!has("192.168.1.9", "10.42.0.77") && !has("fe80::1", "fe80::2"));
    }

    /// Requirements: RP-232.
    #[test]
    fn the_key_stays_when_the_certificate_is_made_anew() {
        let dir = tempfile::tempdir().unwrap();
        let names = vec!["ovdj".to_string()];
        let open = |names: &[String], now| Identity::open(dir.path(), names, None, now).unwrap().key;
        let read = || std::fs::read_to_string(dir.path().join(FILE)).unwrap();
        let first = open(&names, NOW);
        assert_eq!(first.len(), 64);
        let file = read();
        assert_eq!((open(&names, NOW + 400 * DAY), read()), (first.clone(), file.clone()), "the same file");
        assert_eq!(open(&names, NOW + 700 * DAY), first, "soon run out");
        assert_ne!(read(), file);
        assert_eq!(open(&["rink".to_string()], NOW + 700 * DAY), first, "another name");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(dir.path().join(FILE)).unwrap().permissions().mode() & 0o777, 0o600);
        }
        assert_ne!(Identity::open(tempfile::tempdir().unwrap().path(), &names, None, NOW).unwrap().key, first, "each box has its own");
    }

    /// A box has no clock that runs while it is off: until it has asked the internet it is at the day its system was built (#834).
    /// Requirements: RP-232.
    #[test]
    fn a_clock_that_is_behind_changes_no_certificate() {
        let names = vec!["ovdj".to_string()];
        let dir = tempfile::tempdir().unwrap();
        let open = |now| {
            let key = Identity::open(dir.path(), &names, None, now).unwrap().key;
            (key, std::fs::read_to_string(dir.path().join(FILE)).unwrap())
        };
        let first = open(NOW);
        for back in [2, 56, 400, 5000] {
            assert!(open(NOW - back * DAY) == first, "{back} days behind");
        }
        assert!(open(0) == first, "no time at all");
        assert!(open(NOW + DAY) == first, "and right again");

        // the first start is the one that is behind: the certificate is good by the right time too
        let dir = tempfile::tempdir().unwrap();
        let open = |now| {
            Identity::open(dir.path(), &names, None, now).unwrap();
            std::fs::read_to_string(dir.path().join(FILE)).unwrap()
        };
        let first = open(NOW - 56 * DAY);
        assert!(open(NOW) == first && open(NOW - 56 * DAY) == first);
    }

    /// Requirements: RP-232.
    #[test]
    fn the_page_without_encryption_leads_to_this_computer_only() {
        let names = vec!["ovdj.local".to_string(), "ovdj".to_string()];
        let venue: IpAddr = "192.168.1.9".parse().unwrap();
        for host in [Some("ovdj.local"), Some("evil.example"), None] {
            assert_eq!(at_encrypted(Some(venue), host, &names, 443), "https://192.168.1.9/", "where it came to, whatever it asked for");
        }
        let v6 = |host| at_encrypted(Some("fe80::1".parse().unwrap()), host, &names, 443);
        assert_eq!(v6(Some("ovdj")), "https://ovdj/");
        assert_eq!(at_encrypted(None, Some("192.168.1.9:80"), &names, 8443), "https://192.168.1.9:8443/");
        for bad in ["evil.example", "\"><script>", ""] {
            assert_eq!(v6(Some(bad)), "https://ovdj.local/", "{bad}");
        }
        let page = |lang| only_encrypted("https://192.168.1.9/", lang, false);
        assert!(page(None).contains("href=\"https://192.168.1.9/\""));
        assert!(page(Some("sv-SE,sv;q=0.9,en;q=0.8")).contains("krypterat"));
        assert!(page(Some("en-GB,sv;q=0.5")).contains("encrypted"));
        assert!(!page(None).contains("QR"));
        for (lang, says) in [("en", "The QR code no longer works"), ("sv", "QR-koden gäller inte längre")] {
            assert!(only_encrypted("https://ovdj.local/", Some(lang), true).contains(says));
        }
    }

    /// A full card, a damaged file or an odd name stops no music.
    /// Requirements: RP-232.
    #[test]
    fn a_key_that_cannot_be_kept_or_read_still_lets_the_engine_start() {
        let now = 1_800_000_000;
        // nowhere to write, for root too: the folder is a file
        let dir = tempfile::tempdir().unwrap();
        let no_folder = dir.path().join("full");
        std::fs::write(&no_folder, "").unwrap();
        assert!(Identity::open(&no_folder, &["ovdj".into()], None, now).is_ok());
        assert!(Identity::open(dir.path(), &["\u{e5}kes".into(), "ovdj".into()], None, now).is_ok());

        let file = dir.path().join(FILE);
        let first = Identity::open(dir.path(), &[], None, now).unwrap().key;
        let whole: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        let other: serde_json::Value = {
            let d = tempfile::tempdir().unwrap();
            Identity::open(d.path(), &[], None, now).unwrap();
            serde_json::from_slice(&std::fs::read(d.path().join(FILE)).unwrap()).unwrap()
        };
        let with = |field: &str, v: serde_json::Value| {
            let mut k = whole.clone();
            k[field] = v;
            std::fs::write(&file, k.to_string()).unwrap();
            let is = Identity::open(dir.path(), &[], None, now).unwrap().key;
            assert_eq!(Identity::open(dir.path(), &[], None, now).unwrap().key, is, "and it is kept");
            is
        };
        assert_eq!(with("certificate", "nothing".into()), first, "the key was whole: Desktop knows the box still");
        assert_eq!(with("certificate", other["certificate"].clone()), first, "one of another key");
        assert_ne!(with("key", "nothing".into()), first);
    }
}
