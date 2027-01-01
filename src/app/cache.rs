use std::collections::{BTreeMap, VecDeque};

use serde_json::{json, Value};

use super::flow::{Got, Need};
use crate::app::App;
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::utils::catalog::catalog_text;
use crate::shared::utils::constants::DAY_MS;
use crate::shared::utils::sensitive::mask;
use crate::shared::utils::text::encode_uri_component;
use crate::shared::utils::time::{clock_text_in, Zone};

pub const DIR: &str = "app:/data/list-cache";
pub const LAST_USER: &str = "app:/data/list-cache/last-user.json";
pub const MATERIALS: &str = "materials";
pub const APPLICATIONS: &str = "applications";
pub const CODE_SESSIONS: &str = "codeSessions";
pub const HOME: &str = "home";
pub const VIEWS: &str = "views";

const MAX_AGE_MS: f64 = 7.0 * DAY_MS;
const NAMES: [&str; 5] = [MATERIALS, APPLICATIONS, CODE_SESSIONS, HOME, VIEWS];

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub saved_at: f64,
    pub view: Value,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lists(BTreeMap<String, BTreeMap<String, Entry>>);

impl Lists {
    pub fn get(&self, key: &str, sub: &str) -> Option<&Entry> {
        self.0.get(key)?.get(sub)
    }

    pub fn put(&mut self, key: &str, sub: &str, entry: Entry) -> bool {
        if !NAMES.contains(&key) {
            return false;
        }
        self.0.entry(key.into()).or_default().insert(sub.into(), entry);
        true
    }

    fn to_json(&self, user: &str, version: &str) -> Value {
        let mut object: serde_json::Map<String, Value> = self
            .0
            .iter()
            .map(|(name, entries)| {
                (
                    name.clone(),
                    Value::Object(entries.iter().map(|(sub, entry)| (sub.clone(), entry_json(entry))).collect()),
                )
            })
            .collect();
        object.insert("userId".into(), user.into());
        object.insert("version".into(), version.into());
        Value::Object(object)
    }

    fn from_json(value: &Value, user: &str, version: &str, now: f64) -> Option<Lists> {
        let object = value.as_object()?;
        if object.get("userId")?.as_str()? != user || object.get("version")?.as_str()? != version {
            return None;
        }
        let mut lists = Lists::default();
        for (name, entries) in object.iter().filter(|(name, _)| !["userId", "version"].contains(&name.as_str())) {
            if !NAMES.contains(&name.as_str()) {
                return None;
            }
            for (sub, value) in entries.as_object().into_iter().flatten() {
                if let Some(entry) = entry_from(value, now) {
                    lists.put(name, sub, entry);
                }
            }
        }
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

#[derive(Debug, Default)]
pub struct Refusals {
    pub(super) seen: u64,
    every_list: u64,
    lists: BTreeMap<&'static str, u64>,
}

impl Refusals {
    pub fn mark(&mut self, name: &'static str, failure: &ApiFailure) {
        if !failure.refused() {
            return;
        }
        self.seen += 1;
        if failure.kind == ErrorKind::Unauthorized {
            self.every_list = self.seen;
        } else {
            self.lists.insert(name, self.seen);
        }
    }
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
    began: u64,
    queued: u64,
}

impl CacheRead {
    pub fn start(&mut self, app: &mut App) -> Need {
        self.sign_in = app.auth.sessions.sign_in();
        self.began = app.library.refusals.seen;
        if app.library.take_cache_clear() {
            self.stage = Stage::Clear;
            self.user = app.user_id.clone();
            return clear();
        }
        self.stage = Stage::LastUser;
        read_last_user()
    }

    pub fn advance(&mut self, app: &mut App, now: f64, got: &Got) -> Option<Need> {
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
                self.give_views(app);
                None
            }
            Stage::Cache => {
                self.lists = storage_json(got)
                    .and_then(|value| Lists::from_json(&value, &self.user, &app.version, now))
                    .unwrap_or_default();
                self.stage = Stage::Ready;
                self.give_views(app);
                None
            }
            Stage::Ready => None,
        }
    }

    fn give_views(&self, app: &mut App) {
        if app.auth.sessions.sign_in() == self.sign_in && !self.refused_since(app, VIEWS) {
            let entries = self.lists.0.get(VIEWS).cloned().unwrap_or_default();
            app.views().load(entries);
        }
    }

    pub fn entry_for(&self, current_user: &str, key: &str, sub: &str) -> Option<&Entry> {
        if self.user.is_empty() || (!current_user.is_empty() && current_user != self.user) {
            return None;
        }
        self.lists.get(key, sub)
    }

    pub fn kept_entry(&self, app: &App, key: &str, sub: &str) -> Option<&Entry> {
        if app.auth.sessions.sign_in() != self.sign_in || self.refused_since(app, key) {
            return None;
        }
        self.entry_for(&app.user_id, key, sub)
    }

    fn refused_since(&self, app: &App, key: &str) -> bool {
        let refusals = &app.library.refusals;
        refusals.every_list > self.began || refusals.lists.get(key).is_some_and(|at| *at > self.began)
    }

    pub fn save(&mut self, key: &str, sub: &str, view: Value, now: f64, app: &App) -> Option<Need> {
        if mask(sub, now).found() || !self.open(key, app) {
            return None;
        }
        let view = masked(view, now);
        if !self.lists.put(key, sub, Entry { saved_at: now, view }) {
            return None;
        }
        self.write(app)
    }

    pub fn save_views(&mut self, app: &App) -> Option<Need> {
        if !self.open(VIEWS, app) {
            return None;
        }
        self.take_in_views(app);
        self.write(app)
    }

    fn take_in_views(&mut self, app: &App) {
        if let Some(views) = app.library.views.for_file(app.auth.sessions.sign_in()) {
            self.lists.0.insert(VIEWS.into(), views.clone());
        }
    }

    fn open(&mut self, key: &str, app: &App) -> bool {
        let user = if app.user_id.is_empty() { self.user.clone() } else { app.user_id.clone() };
        if user.is_empty() || self.user.is_empty() || app.auth.sessions.sign_in() != self.sign_in || self.refused_since(app, key) {
            return false;
        }
        let refusals = &app.library.refusals;
        for (name, at) in &refusals.lists {
            if *at > self.began {
                self.lists.0.remove(*name);
            }
        }
        self.queued = refusals.seen;
        if self.user != user {
            self.lists = Lists::default();
            self.last_user.clear();
            self.writes.push_back(clear());
        }
        self.user = user;
        true
    }

    /// A file that has kept views gets the newest ones from every writer, so a removed one cannot come back.
    fn file(&mut self, app: &App) -> Value {
        if self.lists.0.contains_key(VIEWS) {
            self.take_in_views(app);
        }
        self.lists.to_json(&self.user, &app.version)
    }

    fn write(&mut self, app: &App) -> Option<Need> {
        let value = self.file(app);
        self.writes.push_back(make_dir());
        self.writes.push_back(write_user(&self.user, &value));
        if self.last_user != self.user {
            self.writes.push_back(write_last_user(&self.user));
            self.last_user = self.user.clone();
        }
        self.writes.pop_front()
    }

    pub fn seed(&mut self, key: &str, sub: &str, view: Value, saved_at: f64) {
        self.lists.put(
            key,
            sub,
            Entry {
                saved_at,
                view: masked(view, saved_at),
            },
        );
    }

    pub fn refused(&mut self, key: &str, failure: &ApiFailure, app: &App) -> Option<Need> {
        match failure.kind {
            ErrorKind::Unauthorized => {
                self.lists = Lists::default();
                self.last_user.clear();
                self.writes.clear();
                Some(clear())
            }
            ErrorKind::Forbidden => {
                self.lists.0.remove(key)?;
                let value = self.file(app);
                Some(write_user(&self.user, &value))
            }
            _ => None,
        }
    }

    pub fn next_write(&mut self, app: &App) -> Option<Need> {
        if app.auth.sessions.sign_in() != self.sign_in || app.library.refusals.seen != self.queued {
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

pub(crate) fn masked(value: Value, now: f64) -> Value {
    match value {
        Value::String(text) => Value::String(mask(&text, now).text),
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

    fn both(materials: f64, applications: f64) -> Lists {
        let mut lists = Lists::default();
        lists.put(MATERIALS, "doc|", entry(materials));
        lists.put(APPLICATIONS, "", entry(applications));
        lists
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
        let lists = both(10.0, 11.0);
        let value = lists.to_json("u1", "1.0.0");
        assert!(Lists::from_json(&value, "u1", "1.0.0", 20.0).is_some());
        assert!(Lists::from_json(&value, "u2", "1.0.0", 20.0).is_none());
        assert!(Lists::from_json(&value, "u1", "2.0.0", 20.0).is_none());
        let mut poisoned = value.clone();
        poisoned["chat"] = json!({});
        assert!(Lists::from_json(&poisoned, "u1", "1.0.0", 20.0).is_none());
    }

    #[test]
    fn a_file_of_the_earlier_shape_keeps_its_materials() {
        let value = json!({ "userId": "u1", "version": "1.0.0", "materials": { "doc|": entry_json(&entry(1.0)) }, "applications": entry_json(&entry(1.0)) });
        let lists = Lists::from_json(&value, "u1", "1.0.0", 2.0).unwrap();
        assert!(lists.get(MATERIALS, "doc|").is_some());
        assert!(lists.get(APPLICATIONS, "").is_none());
    }

    #[test]
    fn entries_older_than_seven_days_are_dropped() {
        let lists = both(0.0, MAX_AGE_MS);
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
        queued.sign_in = 1;
        assert!(queued.next_write(&app).is_none());
        queued.sign_in = 0;
        assert!(queued.next_write(&app).is_none());
        assert!(ready(1).save(MATERIALS, "doc|", json!({}), 1.0, &app_of("")).is_none());
    }

    #[test]
    fn a_kept_entry_is_not_given_after_a_refusal_or_a_sign_in_change() {
        let mut lists = Lists::default();
        lists.put(APPLICATIONS, "", entry(1.0));
        let read = CacheRead {
            stage: Stage::Ready,
            user: "u1".into(),
            lists,
            ..CacheRead::default()
        };
        let mut app = app_of("u1");
        assert!(read.kept_entry(&app, APPLICATIONS, "").is_some());
        assert!(CacheRead {
            sign_in: 1,
            lists: read.lists.clone(),
            user: "u1".into(),
            ..CacheRead::default()
        }
        .kept_entry(&app, APPLICATIONS, "")
        .is_none());
        let refused = ApiFailure {
            kind: ErrorKind::Unauthorized,
            status: 401,
            code: "X".into(),
            message: "x".into(),
            user_message: None,
            details: None,
        };
        app.library.refusals.mark(APPLICATIONS, &refused);
        assert!(read.kept_entry(&app, APPLICATIONS, "").is_none());
    }

    #[test]
    fn the_updated_line_reads_as_a_korean_clock() {
        let zone = Zone::new(540);
        let at = zone.parse("2026-12-21T15:20:00+09:00").unwrap().ms;
        assert_eq!(updated_line_in("ko", at, zone), "마지막 업데이트 오후 3:20");
        assert_eq!(updated_line_in("en", at, zone), "Last updated 3:20 PM");
    }
}
