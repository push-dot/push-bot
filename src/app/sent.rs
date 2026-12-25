use std::collections::BTreeMap;

use exact_runner::Store;
use serde_json::{json, Map, Value as Json};

use crate::app::flow::{Got, Need};
use crate::app::App;
use crate::shared::utils::resident_number::mask_resident_numbers;
use crate::shared::utils::text::{encode_uri_component, same_message_text};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Kept {
    pub text: String,
    pub raw: Option<String>,
    pub body: Option<Json>,
    pub key: String,
    pub known: Vec<String>,
    pub at: f64,
    pub files: bool,
}

impl Kept {
    pub fn create(app: &mut App, store: &Store, now: f64, kept: Option<&Kept>, text: &str, body: &Json) -> Kept {
        let mut masked = body.clone();
        for field in ["title", "text"] {
            if let Some(value) = masked.get(field).and_then(Json::as_str) {
                let value = mask_resident_numbers(value, now).text;
                masked[field] = json!(value);
            }
        }
        let same = kept.filter(|kept| kept.body.as_ref() == Some(&masked) && kept.raw.as_deref().is_none_or(|raw| raw == text));
        Kept {
            text: mask_resident_numbers(text, now).text,
            raw: Some(text.into()),
            body: Some(masked),
            key: same.map_or_else(|| app.auth.key(store), |kept| kept.key.clone()),
            known: vec![],
            ..Kept::default()
        }
    }

    pub fn message(now: f64, text: &str, known: Vec<String>) -> Kept {
        Kept {
            text: mask_resident_numbers(text, now).text,
            raw: Some(text.into()),
            known,
            ..Kept::default()
        }
    }

    pub fn stored_in<'a>(&self, said: impl IntoIterator<Item = (&'a str, &'a str)>) -> bool {
        let sent = self.raw.as_deref().unwrap_or(&self.text);
        said.into_iter()
            .any(|(id, body)| !self.known.iter().any(|known| known == id) && same_message_text(body, sent))
    }

    fn to_json(&self) -> Json {
        json!({ "text": self.text, "body": self.body, "key": self.key, "known": self.known, "at": self.at, "files": self.files })
    }

    fn from_json(value: &Json) -> Option<Kept> {
        Some(Kept {
            text: value.get("text")?.as_str()?.into(),
            raw: None,
            at: value.get("at").and_then(Json::as_f64).unwrap_or_default(),
            files: value.get("files").and_then(Json::as_bool).unwrap_or_default(),
            body: value.get("body").filter(|body| !body.is_null()).cloned(),
            key: value.get("key")?.as_str()?.into(),
            known: value
                .get("known")?
                .as_array()?
                .iter()
                .filter_map(|id| id.as_str().map(str::to_string))
                .collect(),
        })
    }
}

pub const CODE: &str = "send";
pub const CHAT: &str = "chat";

fn path(user: &str, owner: &str) -> String {
    format!("{}/{}.{owner}.json", crate::app::drafts::DIR, encode_uri_component(user))
}

pub fn read(user: &str, owner: &str) -> Need {
    Need::Storage("fs.readFile", json!({ "path": path(user, owner) }))
}

pub fn make_dir() -> Need {
    Need::Storage("fs.mkdir", json!({ "path": crate::app::drafts::DIR }))
}

fn file_of(got: &Got, user: &str) -> Map<String, Json> {
    let Got::Storage(Ok(value)) = got else {
        return Map::new();
    };
    value
        .get("base64")
        .and_then(Json::as_str)
        .and_then(exact_runner::agent::unbase64)
        .and_then(|bytes| serde_json::from_slice::<Json>(&bytes).ok())
        .filter(|file| file.get("userId").and_then(Json::as_str) == Some(user))
        .and_then(|file| file.get("sends")?.as_object().cloned())
        .unwrap_or_default()
}

pub fn all(got: &Got, user: &str) -> BTreeMap<String, Kept> {
    file_of(got, user)
        .iter()
        .filter_map(|(route, value)| Some((route.clone(), Kept::from_json(value)?)))
        .collect()
}

pub fn write_all(user: &str, owner: &str, entries: &BTreeMap<String, Kept>) -> Need {
    let sends: Map<String, Json> = entries.iter().map(|(route, kept)| (route.clone(), kept.to_json())).collect();
    put(user, owner, sends)
}

fn put(user: &str, owner: &str, sends: Map<String, Json>) -> Need {
    let text = json!({ "userId": user, "sends": sends }).to_string();
    Need::Storage("fs.atomicWriteFile", json!({ "path": path(user, owner), "text": text }))
}

pub fn found(got: &Got, user: &str, route: &str) -> Option<Kept> {
    file_of(got, user).get(route).and_then(Kept::from_json)
}

pub fn write(got: &Got, user: &str, route: &str, kept: Option<&Kept>) -> Need {
    let mut sends = file_of(got, user);
    match kept {
        Some(kept) => sends.insert(route.into(), kept.to_json()),
        None => sends.remove(route),
    };
    put(user, CODE, sends)
}
