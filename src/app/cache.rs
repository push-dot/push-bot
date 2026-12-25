use std::collections::{BTreeMap, VecDeque};

use serde_json::{json, Value};

use super::flow::{Got, Need};
use crate::app::App;
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::constants::DAY_MS;
use crate::shared::utils::resident_number::mask_resident_numbers;
use crate::shared::utils::text::encode_uri_component;
use crate::shared::utils::time::{clock_text_in, Zone};

pub const DIR: &str = "app:/data/list-cache";
pub const LAST_USER: &str = "app:/data/list-cache/last-user.json";
pub const MATERIALS: &str = "materials";
pub const APPLICATIONS: &str = "applications";

const MAX_AGE_MS: f64 = 7.0 * DAY_MS;
const ALLOWED: [&str; 4] = ["userId", "version", "materials", "applications"];

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub saved_at: f64,
    pub view: Value,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lists {
    materials: BTreeMap<String, Entry>,
    applications: Option<Entry>,
}

impl Lists {
    pub fn get(&self, key: &str, sub: &str) -> Option<&Entry> {
        match key {
            MATERIALS => self.materials.get(sub),
            APPLICATIONS => self.applications.as_ref(),
            _ => None,
        }
    }

    pub fn put(&mut self, key: &str, sub: &str, entry: Entry) -> bool {
        match key {
            MATERIALS => {
                self.materials.insert(sub.into(), entry);
                true
            }
            APPLICATIONS => {
                self.applications = Some(entry);
                true
            }
            _ => false,
        }
    }

    fn to_json(&self, user: &str, version: &str) -> Value {
        let materials: serde_json::Map<String, Value> = self.materials.iter().map(|(key, entry)| (key.clone(), entry_json(entry))).collect();
        json!({
            "userId": user,
            "version": version,
            "materials": materials,
            "applications": self.applications.as_ref().map(entry_json),
        })
    }

    fn from_json(value: &Value, user: &str, version: &str, now: f64) -> Option<Lists> {
        let object = value.as_object()?;
        if object.keys().any(|key| !ALLOWED.contains(&key.as_str())) {
            return None;
        }
        if object.get("userId")?.as_str()? != user || object.get("version")?.as_str()? != version {
            return None;
        }
        let mut lists = Lists::default();
        if let Some(materials) = object.get("materials").and_then(Value::as_object) {
            for (key, value) in materials {
                if let Some(entry) = entry_from(value, now) {
                    lists.materials.insert(key.clone(), entry);
                }
            }
        }
        lists.applications = object.get("applications").and_then(|value| entry_from(value, now));
        Some(lists)
    }
}

fn entry_json(entry: &Entry) -> Value {
    json!({ "savedAt": entry.saved_at, "view": entry.view })
}

fn entry_from(value: &Value, now: f64) -> Option<Entry> {
    let object = value.as_object()?;
    let saved_at = object.get("savedAt")?.as_f64()?;
    if !saved_at.is_finite() || now - saved_at > MAX_AGE_MS {
        return None;
    }
    let view = object.get("view")?.clone();
    Some(Entry { saved_at, view })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Stage {
    #[default]
    LastUser,
    Clear,
    Cache,
    Ready,
}

#[derive(Debug, Default)]
pub struct CacheRead {
    stage: Stage,
    user: String,
    last_user: String,
    lists: Lists,
    writes: VecDeque<Need>,
    sign_in: u64,
}

impl CacheRead {
    pub fn start(&mut self, app: &mut App) -> Need {
        self.sign_in = app.auth.sessions.sign_in();
        if app.library.take_cache_clear() {
            self.stage = Stage::Clear;
            self.user = app.user_id.clone();
            return clear();
        }
        self.stage = Stage::LastUser;
        read_last_user()
    }

    pub fn advance(&mut self, app: &App, now: f64, got: &Got) -> Option<Need> {
        match self.stage {
            Stage::LastUser => {
                self.last_user = storage_json(got)
                    .and_then(|value| value.get("userId")?.as_str().map(str::to_string))
                    .unwrap_or_default();
                if !app.user_id.is_empty() {
                    self.user = app.user_id.clone();
                    if !self.last_user.is_empty() && self.last_user != self.user {
                        self.stage = Stage::Clear;
                        return Some(clear());
                    }
                } else if !self.last_user.is_empty() {
                    self.user = self.last_user.clone();
                } else {
                    self.stage = Stage::Ready;
                    return None;
                }
                self.stage = Stage::Cache;
                Some(read_user(&self.user))
            }
            Stage::Clear => {
                self.lists = Lists::default();
                self.last_user.clear();
                self.stage = Stage::Ready;
                None
            }
            Stage::Cache => {
                self.lists = storage_json(got)
                    .and_then(|value| Lists::from_json(&value, &self.user, &app.version, now))
                    .unwrap_or_default();
                self.stage = Stage::Ready;
                None
            }
            Stage::Ready => None,
        }
    }

    pub fn entry_for(&self, current_user: &str, key: &str, sub: &str) -> Option<&Entry> {
        if self.user.is_empty() || (!current_user.is_empty() && current_user != self.user) {
            return None;
        }
        self.lists.get(key, sub)
    }

    pub fn save(&mut self, key: &str, sub: &str, view: Value, now: f64, app: &App) -> Option<Need> {
        let user = if app.user_id.is_empty() { self.user.clone() } else { app.user_id.clone() };
        if user.is_empty() || self.user.is_empty() || app.auth.sessions.sign_in() != self.sign_in || mask_resident_numbers(sub, now).found {
            return None;
        }
        if self.user != user {
            self.lists = Lists::default();
            self.last_user.clear();
            self.writes.push_back(clear());
        }
        self.user = user;
        if !self.lists.put(
            key,
            sub,
            Entry {
                saved_at: now,
                view: masked(view, now),
            },
        ) {
            return None;
        }
        let value = self.lists.to_json(&self.user, &app.version);
        self.writes.push_back(make_dir());
        self.writes.push_back(write_user(&self.user, &value));
        if self.last_user != self.user {
            self.writes.push_back(write_last_user(&self.user));
            self.last_user = self.user.clone();
        }
        self.writes.pop_front()
    }

    pub fn next_write(&mut self, sign_in: u64) -> Option<Need> {
        if sign_in != self.sign_in {
            self.writes.clear();
        }
        self.writes.pop_front()
    }
}

pub fn updated_line_in(language: &str, saved_at: f64, zone: Zone) -> String {
    catalog_text(language, "app.updated", &[("time", &clock_text_in(language, &zone.at(saved_at)))])
}

fn storage_json(got: &Got) -> Option<Value> {
    let value = match got {
        Got::Storage(Ok(value)) => value,
        _ => return None,
    };
    let bytes = exact_runner::agent::unbase64(value.get("base64")?.as_str()?)?;
    serde_json::from_slice(&bytes).ok()
}

fn read_last_user() -> Need {
    Need::Storage("fs.readFile", json!({ "path": LAST_USER }))
}

fn user_path(user: &str) -> String {
    format!("{DIR}/{}.json", encode_uri_component(user))
}

fn read_user(user: &str) -> Need {
    Need::Storage("fs.readFile", json!({ "path": user_path(user) }))
}

fn write_user(user: &str, value: &Value) -> Need {
    Need::Storage("fs.atomicWriteFile", json!({ "path": user_path(user), "text": value.to_string() }))
}

fn write_last_user(user: &str) -> Need {
    Need::Storage(
        "fs.atomicWriteFile",
        json!({ "path": LAST_USER, "text": json!({ "userId": user }).to_string() }),
    )
}

fn masked(value: Value, now: f64) -> Value {
    match value {
        Value::String(text) => Value::String(mask_resident_numbers(&text, now).text),
        Value::Array(items) => items.into_iter().map(|item| masked(item, now)).collect(),
        Value::Object(fields) => Value::Object(fields.into_iter().map(|(key, item)| (key, masked(item, now))).collect()),
        other => other,
    }
}

fn make_dir() -> Need {
    Need::Storage("fs.mkdir", json!({ "path": DIR }))
}

pub fn clear() -> Need {
    Need::Storage("fs.rm", json!({ "path": DIR }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(saved_at: f64) -> Entry {
        Entry {
            saved_at,
            view: json!({ "rows": [] }),
        }
    }

    #[test]
    fn only_the_materials_and_applications_keys_are_stored() {
        let mut lists = Lists::default();
        assert!(!lists.put("chat", "", entry(0.0)));
        assert!(!lists.put("vault", "", entry(0.0)));
        assert!(lists.put(MATERIALS, "doc|", entry(1.0)));
        assert!(lists.put(APPLICATIONS, "", entry(2.0)));
        let value = lists.to_json("u1", "1.0.0");
        assert!(value.get("chat").is_none());
        assert!(value.get("vault").is_none());
        assert_eq!(lists.get(MATERIALS, "doc|").map(|e| e.saved_at), Some(1.0));
        assert_eq!(lists.get(APPLICATIONS, "").map(|e| e.saved_at), Some(2.0));
    }

    #[test]
    fn a_cache_from_another_user_or_version_or_with_an_unknown_key_is_refused() {
        let lists = Lists {
            materials: BTreeMap::from([("doc|".into(), entry(10.0))]),
            applications: Some(entry(11.0)),
        };
        let value = lists.to_json("u1", "1.0.0");
        assert!(Lists::from_json(&value, "u1", "1.0.0", 20.0).is_some());
        assert!(Lists::from_json(&value, "u2", "1.0.0", 20.0).is_none());
        assert!(Lists::from_json(&value, "u1", "2.0.0", 20.0).is_none());
        let mut poisoned = value.clone();
        poisoned["chat"] = json!({});
        assert!(Lists::from_json(&poisoned, "u1", "1.0.0", 20.0).is_none());
    }

    #[test]
    fn entries_older_than_seven_days_are_dropped() {
        let lists = Lists {
            materials: BTreeMap::from([("doc|".into(), entry(0.0))]),
            applications: Some(entry(MAX_AGE_MS)),
        };
        let value = lists.to_json("u1", "1.0.0");
        let fresh = Lists::from_json(&value, "u1", "1.0.0", MAX_AGE_MS).unwrap();
        assert_eq!(fresh.get(MATERIALS, "doc|").map(|e| e.saved_at), Some(0.0));
        let later = Lists::from_json(&value, "u1", "1.0.0", MAX_AGE_MS + 1.0).unwrap();
        assert!(later.get(MATERIALS, "doc|").is_none());
        assert!(later.get(APPLICATIONS, "").is_some());
    }

    #[test]
    fn a_list_is_not_written_over_a_users_cache_that_was_never_read() {
        let mut cache = CacheRead::default();
        assert!(cache.save(MATERIALS, "doc|", json!({ "rows": [] }), 1.0, &app_of("u1")).is_none());
        assert!(cache.writes.is_empty());
    }

    fn app_of(user: &str) -> App {
        let mut app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
        app.user_id = user.into();
        app
    }

    #[test]
    fn a_write_that_arrives_after_sign_out_is_dropped() {
        let ready = |sign_in| CacheRead {
            stage: Stage::Ready,
            user: "u1".into(),
            sign_in,
            ..CacheRead::default()
        };
        let app = app_of("u1");
        let mut queued = ready(0);
        assert!(queued.save(MATERIALS, "doc|", json!({}), 1.0, &app).is_some());
        assert!(queued.next_write(1).is_none());
        assert!(queued.next_write(0).is_none());
        assert!(ready(1).save(MATERIALS, "doc|", json!({}), 1.0, &app_of("")).is_none());
    }

    #[test]
    fn the_updated_line_reads_as_a_korean_clock() {
        let zone = Zone::new(540);
        let at = zone.parse("2026-12-21T15:20:00+09:00").unwrap().ms;
        assert_eq!(updated_line_in("ko", at, zone), "마지막 업데이트 오후 3:20");
        assert_eq!(updated_line_in("en", at, zone), "Last updated PM 3:20");
    }
}
