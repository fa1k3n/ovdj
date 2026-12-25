//! What the engine tells people (#259): a message with an ID and its values, so that a screen says it in its own
//! language, and the English text beside them, for a screen that does not know the ID. The English is written once, in
//! `clients/ovcp-web/lang/engine.en.json`; the other languages are beside it, and only the screens read those.

use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, fmt, ops::Deref, sync::LazyLock};

const ENGLISH: &str = include_str!("../../clients/ovcp-web/lang/engine.en.json");
static TEXTS: LazyLock<BTreeMap<String, String>> = LazyLock::new(|| serde_json::from_str(ENGLISH).expect("engine.en.json"));

/// It reads as its English text (`&str`). One made from a text alone has no ID: words from elsewhere, such as the system's.
#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    id: Option<&'static str>,
    values: Map<String, Value>,
    text: String,
}

/// `msg!("lane.none_playable", lane = name)`: a value is a text, a number or another message.
#[macro_export]
macro_rules! msg {
    ($id:literal $(, $key:ident = $value:expr)* $(,)?) => {
        $crate::Message::new($id, [$((stringify!($key), $value.into())),*])
    };
}

impl Message {
    pub fn new<const N: usize>(id: &'static str, values: [(&str, Value); N]) -> Message {
        let mut text = TEXTS.get(id).unwrap_or_else(|| panic!("no message {id} in engine.en.json")).clone();
        for (k, v) in &values {
            let place = format!("{{{k}}}");
            debug_assert!(text.contains(&place), "{id} has no {place}");
            // the values as they are, never as another place
            text = text.replace(&place, &words(v).replace('{', "\u{1}"));
        }
        debug_assert!(!text.contains('{'), "{id} lacks a value: {text}");
        let text = text.replace('\u{1}', "{");
        Message { id: Some(id), values: values.into_iter().map(|(k, v)| (k.to_string(), v)).collect(), text }
    }

    /// The message by the texts of another language, its values as they are; one that is not there is in English.
    pub fn by(&self, texts: &BTreeMap<String, String>) -> String {
        let Some(t) = self.id.and_then(|id| texts.get(id)) else { return self.text.clone() };
        self.values.iter().fold(t.clone(), |t, (k, v)| t.replace(&format!("{{{k}}}"), &words(v)))
    }

    pub fn id(&self) -> Option<&'static str> {
        self.id
    }

    /// Put it into what is sent: the text at `key`, and with an ID `key_id` and `key_values` (`id` and `values` for the key `message`).
    pub fn put(&self, key: &str, body: &mut Map<String, Value>) {
        body.insert(key.into(), self.text.clone().into());
        if let Some(id) = self.id {
            let own = |x: &str| if key == "message" { x.to_string() } else { format!("{key}_{x}") };
            body.insert(own("id"), id.into());
            body.insert(own("values"), self.values.clone().into());
        }
    }
}

/// A value's English: a message inside a message has its own.
fn words(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Object(m) => m.get("text").and_then(Value::as_str).unwrap_or_default().to_string(),
        v => v.to_string(),
    }
}

/// `{"id":…,"values":{…},"text":…}`, as in a refusal or as a value of another message; without an ID the text alone.
impl From<Message> for Value {
    fn from(m: Message) -> Value {
        match m.id {
            Some(id) => json!({"id": id, "values": m.values, "text": m.text}),
            None => m.text.into(),
        }
    }
}

impl From<String> for Message {
    fn from(text: String) -> Message {
        Message { id: None, values: Map::new(), text }
    }
}

impl From<&str> for Message {
    fn from(text: &str) -> Message {
        text.to_string().into()
    }
}

impl Deref for Message {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}

impl fmt::Display for Message {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl PartialEq<&str> for Message {
    fn eq(&self, o: &&str) -> bool {
        self.text == *o
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{collections::BTreeSet, path::Path};

    #[test]
    fn a_message_has_its_text_its_id_and_its_values() {
        let why = msg!("output.gone");
        let m = msg!("pfl.ended", why = why);
        assert_eq!(m, "Listening ended: The sound output stopped: the device is gone (unplugged or switched off?)");
        let mut body = Map::new();
        m.put("message", &mut body);
        assert_eq!((&body["id"], &body["values"]["why"]["id"]), (&json!("pfl.ended"), &json!("output.gone")));
        let mut body = Map::new();
        msg!("output.none", why = "x").put("error", &mut body);
        assert_eq!(Value::Object(body), json!({"error": "No sound output: x", "error_id": "output.none", "error_values": {"why": "x"}}));
        // words from elsewhere: only the text
        assert_eq!(Value::from(Message::from("cannot save")), json!("cannot save"));
        // a name with a place in it stays a name
        assert_eq!(msg!("lane.with_no_song", lane = "{with}", with = "B"), "{with} did not start with B: it has no song to play");
    }

    /// The places for values in a text.
    fn places(t: &str) -> BTreeSet<&str> {
        t.split('{').skip(1).map(|x| x.split('}').next().unwrap()).collect()
    }

    /// Every message the engine sends is in the English file, none there is unused, and each language has the same
    /// with the same values.
    #[test]
    fn the_catalogues_are_whole() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut used = BTreeSet::new();
        let mut dirs = vec![root.join("ovcp/src"), root.join("spotify/src"), root.join("store/src")];
        while let Some(d) = dirs.pop() {
            for f in std::fs::read_dir(d).unwrap().map(|f| f.unwrap().path()) {
                if f.is_dir() {
                    dirs.push(f);
                } else if f.extension().is_some_and(|x| x == "rs") {
                    let t = std::fs::read_to_string(&f).unwrap();
                    used.extend(t.split("msg!(").skip(1).filter_map(|x| x.trim_start().strip_prefix('"')?.split('"').next().map(String::from)));
                }
            }
        }
        assert_eq!(used, TEXTS.keys().cloned().collect());
        for f in std::fs::read_dir(root.join("clients/ovcp-web/lang")).unwrap().map(|f| f.unwrap().path()) {
            let name = f.file_name().unwrap().to_string_lossy().to_string();
            if name.starts_with("engine.") {
                let t: BTreeMap<String, String> = serde_json::from_str(&std::fs::read_to_string(&f).unwrap()).unwrap();
                assert_eq!(t.keys().collect::<Vec<_>>(), TEXTS.keys().collect::<Vec<_>>(), "{name}");
                for (id, x) in &t {
                    assert_eq!(places(x), places(&TEXTS[id]), "{name}: {id}");
                }
            }
        }
    }
}
