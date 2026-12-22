//! Spotify's Web API, with the owner's own developer app (SP-03, SP-06, SP-07, SP-11): the login is kept as a
//! refresh token, access tokens are refreshed without a client secret (PKCE), and links are looked up here.

use std::path::Path;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{Found, Kind, Link, MAX_TRACKS, TOKEN, Track, Wanted, likeliest};

/// What the web player needs: playing, and reading the account's name.
pub const SCOPES: &[&str] = &["streaming", "user-read-email", "user-read-private", "user-read-playback-state", "user-modify-playback-state"];
const API: &str = "https://api.spotify.com/v1";
const FILE: &str = "web-login.json";

/// The login, kept in DATA/spotify/web-login.json (readable by the owner only).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Saved {
    pub client_id: String,
    pub refresh: String,
    #[serde(default)]
    pub user: Option<String>,
}

pub struct Token {
    pub access: String,
    pub until: Instant,
}

impl Token {
    /// Good for at least another minute.
    pub fn fresh(&self) -> bool {
        self.until > Instant::now() + Duration::from_secs(60)
    }
}

pub fn load(dir: &Path) -> Option<Saved> {
    serde_json::from_str(&std::fs::read_to_string(dir.join(FILE)).ok()?).ok()
}

pub fn save(dir: &Path, s: &Saved) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let path = dir.join(FILE);
    std::fs::write(&path, serde_json::to_string_pretty(s)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok(())
}

pub fn forget(dir: &Path) {
    let _ = std::fs::remove_file(dir.join(FILE));
}

pub fn http() -> reqwest::Client {
    reqwest::Client::builder().timeout(Duration::from_secs(15)).build().expect("http client")
}

/// A new access token from the refresh token. Spotify may hand out a new refresh token too: it goes into `saved`.
pub async fn refresh(http: &reqwest::Client, saved: &mut Saved) -> Result<Token, String> {
    let r = http
        .post(TOKEN)
        .form(&[("grant_type", "refresh_token"), ("refresh_token", saved.refresh.as_str()), ("client_id", saved.client_id.as_str())])
        .send()
        .await
        .map_err(|e| format!("Cannot reach Spotify: {e}"))?;
    let ok = r.status().is_success();
    let v: Value = r.json().await.map_err(|e| format!("Spotify sent something unexpected: {e}"))?;
    if !ok {
        return Err(match v["error"].as_str() {
            Some("invalid_grant") => "The Spotify login has expired. Log in again.".into(),
            _ => format!("Spotify did not renew the login: {}", v["error_description"].as_str().or(v["error"].as_str()).unwrap_or("unknown error")),
        });
    }
    token_from(&v, saved)
}

/// Read a token answer (from a refresh, or from the first login).
pub fn token_from(v: &Value, saved: &mut Saved) -> Result<Token, String> {
    let access = v["access_token"].as_str().ok_or("Spotify sent no access token")?.to_string();
    if let Some(r) = v["refresh_token"].as_str() {
        saved.refresh = r.to_string();
    }
    let secs = v["expires_in"].as_u64().unwrap_or(3600);
    Ok(Token { access, until: Instant::now() + Duration::from_secs(secs) })
}

async fn get(http: &reqwest::Client, token: &str, url: &str) -> Result<Value, (u16, String)> {
    let r = http.get(url).bearer_auth(token).send().await.map_err(|e| (0, format!("Cannot reach Spotify: {e}")))?;
    let status = r.status().as_u16();
    if status == 429 {
        return Err((status, "Spotify is busy; try again in a moment".into()));
    }
    let v: Value = r.json().await.unwrap_or(Value::Null);
    if !(200..300).contains(&status) {
        let msg = v["error"]["message"].as_str().unwrap_or("unknown error").to_string();
        return Err((status, msg));
    }
    Ok(v)
}

/// The account's name, to show who is logged in.
pub async fn user(http: &reqwest::Client, token: &str) -> Option<String> {
    let v = get(http, token, &format!("{API}/me")).await.ok()?;
    v["display_name"].as_str().filter(|s| !s.is_empty()).or(v["id"].as_str()).map(String::from)
}

/// One track from the Web API's JSON; None for episodes, local files and missing items.
pub fn track(v: &Value) -> Option<Track> {
    if v["type"].as_str() != Some("track") || v["is_local"].as_bool() == Some(true) {
        return None;
    }
    Some(Track {
        title: v["name"].as_str()?.to_string(),
        artist: v["artists"][0]["name"].as_str().unwrap_or_default().to_string(),
        uri: v["uri"].as_str()?.to_string(),
        ms: v["duration_ms"].as_u64().unwrap_or(0),
        art: art(&v["album"]["images"]),
    })
}

/// The cover to show from Spotify's `images` (largest first, usually 640, 300 and 64 px): the smallest at least
/// 160 px, sharp on the largest cover a screen draws (In-game's, twice its size on a scaled screen) without
/// fetching the 640 px one; else the largest there is.
pub fn art(images: &Value) -> Option<String> {
    let list = images.as_array()?;
    let side = |i: &Value| i["height"].as_u64().or(i["width"].as_u64()).unwrap_or(0);
    let url = |i: &Value| i["url"].as_str().filter(|u| !u.is_empty()).map(String::from);
    list.iter().filter(|i| side(i) >= 160).min_by_key(|i| side(i)).and_then(url).or_else(|| list.iter().max_by_key(|i| side(i)).and_then(url))
}

/// The tracks on one page of an album's or a playlist's items, and the address of the next page.
pub fn page(v: &Value) -> (Vec<Track>, Option<String>) {
    let items = v["items"].as_array().map(Vec::as_slice).unwrap_or_default();
    let tracks = items
        .iter()
        .filter_map(|i| {
            // Album items are tracks; playlist items wrap them in "track" (older API) or "item".
            let t = if i["type"].is_string() {
                i
            } else if i["track"].is_object() {
                &i["track"]
            } else {
                &i["item"]
            };
            track(t)
        })
        .collect();
    (tracks, v["next"].as_str().map(String::from))
}

/// Look up a link's tracks (SP-06, SP-07).
pub async fn lookup(http: &reqwest::Client, token: &str, link: &Link) -> Result<Vec<Track>, String> {
    let id = &link.id;
    let first = match link.kind {
        Kind::Track => {
            let v = get(http, token, &format!("{API}/tracks/{id}")).await.map_err(|(_, e)| format!("Cannot get the track: {e}"))?;
            return track(&v).map(|t| vec![t]).ok_or_else(|| "That is not a track".into());
        }
        // The album itself first: its cover (its tracks carry none) and its first 50 tracks.
        Kind::Album => format!("{API}/albums/{id}"),
        Kind::Playlist => format!("{API}/playlists/{id}/items?limit=100"),
    };
    let what = if link.kind == Kind::Album { "album" } else { "playlist" };
    let mut url = Some(first);
    let mut out = Vec::new();
    let mut tried_old = false;
    let mut album_art = None;
    while let Some(u) = url.take() {
        let v = match get(http, token, &u).await {
            Ok(v) => v,
            // Spotify renamed a playlist's /tracks to /items; fall back if this account still has the old one.
            Err((404, _)) if link.kind == Kind::Playlist && !tried_old => {
                tried_old = true;
                url = Some(format!("{API}/playlists/{id}/tracks?limit=100"));
                continue;
            }
            Err((_, e)) => return Err(format!("Cannot get the {what}: {e}")),
        };
        let (tracks, next) = if link.kind == Kind::Album && v["tracks"].is_object() {
            album_art = art(&v["images"]);
            page(&v["tracks"])
        } else {
            page(&v)
        };
        out.extend(tracks.into_iter().map(|mut t| {
            if t.art.is_none() {
                t.art = album_art.clone();
            }
            t
        }));
        if out.len() >= MAX_TRACKS {
            out.truncate(MAX_TRACKS);
            break;
        }
        url = next;
    }
    if out.is_empty() {
        return Err("No tracks found".into());
    }
    Ok(out)
}

/// What to search for: by the recording's code, by title and artist, and last by the words alone.
fn searches(want: &Wanted) -> Vec<(String, bool)> {
    // Quotes and colons are Spotify's own marks in a search.
    let words = |s: &str| s.replace(['"', ':'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    let (title, artist) = (words(&want.title), words(&want.artist));
    let mut q = Vec::new();
    if let Some(i) = &want.isrc {
        q.push((format!("isrc:{i}"), true));
    }
    if !title.is_empty() && !artist.is_empty() {
        q.push((format!("track:\"{title}\" artist:\"{artist}\""), false));
    }
    if !title.is_empty() {
        q.push((format!("{title} {artist}").trim().to_string(), false));
    }
    q
}

/// The tracks a file may be, the likeliest first (#176): the first search that finds any is the last one made, as Spotify counts
/// them. At most 10, as it gives no more.
pub async fn find(http: &reqwest::Client, token: &str, want: &Wanted) -> Result<Vec<Found>, String> {
    for (q, isrc) in searches(want) {
        let url =
            reqwest::Url::parse_with_params(&format!("{API}/search"), [("type", "track"), ("limit", "10"), ("q", q.as_str())]).expect("a search");
        let v = get(http, token, url.as_str()).await.map_err(|(_, e)| format!("Cannot search: {e}"))?;
        let mut found: Vec<Found> = page(&v["tracks"]).0.into_iter().map(|track| Found { track, isrc }).collect();
        if !found.is_empty() {
            likeliest(want, &mut found);
            return Ok(found);
        }
    }
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn t(name: &str) -> Value {
        json!({"type": "track", "name": name, "uri": format!("spotify:track:{name}"), "duration_ms": 182500, "artists": [{"name": "BLACKPINK"}], "is_local": false})
    }

    #[test]
    fn tracks_from_the_web_api() {
        let got = track(&t("JUMP")).unwrap();
        assert_eq!((got.title.as_str(), got.artist.as_str(), got.ms), ("JUMP", "BLACKPINK", 182_500));
        assert_eq!(got.uri, "spotify:track:JUMP");
        assert!(track(&json!({"type": "episode", "name": "x", "uri": "spotify:episode:x"})).is_none());
        assert!(track(&json!({"type": "track", "name": "x", "uri": "spotify:local:x", "is_local": true})).is_none());
        assert!(track(&Value::Null).is_none());
        assert_eq!(got.art, None, "no album, no cover");
    }

    /// The cover of a track (#82): the smallest image of 160 px or more, else the largest.
    #[test]
    fn covers_from_the_web_api() {
        let img = |h: u64| json!({"url": format!("https://i.scdn.co/image/{h}"), "height": h, "width": h});
        let mut v = t("Ghosts");
        v["album"] = json!({"images": [img(640), img(300), img(64)]});
        assert_eq!(track(&v).unwrap().art.as_deref(), Some("https://i.scdn.co/image/300"));
        assert_eq!(art(&json!([img(64), img(120)])).as_deref(), Some("https://i.scdn.co/image/120"), "all small: the largest");
        assert_eq!(art(&json!([{"url": "https://x/a"}])).as_deref(), Some("https://x/a"), "no sizes given");
        assert_eq!(art(&json!([])), None);
        assert_eq!(art(&Value::Null), None);
    }

    /// RP-117.
    #[test]
    fn a_file_is_searched_by_its_code_then_its_name() {
        let mut w = Wanted { title: "Rock: \"The\" Rink".into(), artist: "The Zambonis".into(), ms: 1, isrc: Some("SEABC1234567".into()) };
        let q = |w: &Wanted| searches(w).into_iter().map(|(q, _)| q).collect::<Vec<_>>();
        assert_eq!(q(&w), ["isrc:SEABC1234567", "track:\"Rock The Rink\" artist:\"The Zambonis\"", "Rock The Rink The Zambonis"]);
        (w.artist, w.isrc) = (String::new(), None);
        assert_eq!(q(&w), ["Rock The Rink"]);
    }

    #[test]
    fn album_and_playlist_pages() {
        let (a, next) = page(&json!({"items": [t("a1"), t("a2")], "next": "https://api.spotify.com/v1/albums/x/tracks?offset=50"}));
        assert_eq!(a.len(), 2);
        assert!(next.unwrap().contains("offset=50"));
        let (p, next) = page(&json!({"items": [{"track": t("p1")}, {"item": t("p2")}, {"track": null}], "next": null}));
        assert_eq!(p.iter().map(|x| x.title.as_str()).collect::<Vec<_>>(), ["p1", "p2"]);
        assert!(next.is_none());
    }

    #[test]
    fn tokens_and_the_saved_login() {
        let mut s = Saved { client_id: "c".into(), refresh: "r1".into(), user: None };
        let tok = token_from(&json!({"access_token": "a", "expires_in": 3600}), &mut s).unwrap();
        assert!(tok.fresh());
        assert_eq!(s.refresh, "r1", "kept when Spotify sends no new one");
        token_from(&json!({"access_token": "a", "expires_in": 30, "refresh_token": "r2"}), &mut s).map(|t| assert!(!t.fresh())).unwrap();
        assert_eq!(s.refresh, "r2");
        assert!(token_from(&json!({}), &mut s).is_err());

        let dir = std::env::temp_dir().join(format!("ovdj-test-weblogin-{}", std::process::id()));
        save(&dir, &s).unwrap();
        assert_eq!(load(&dir), Some(s));
        forget(&dir);
        assert_eq!(load(&dir), None);
        let _ = std::fs::remove_dir_all(dir);
    }
}
