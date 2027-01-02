use std::collections::{BTreeMap, BTreeSet};

use exact_runner::{DataError, Response, Store, Value};
use serde_json::{json, Value as Json};

use crate::app::cache::{self, CacheRead, Entry};
use crate::app::flow::{Flow, Got, Need, Next, Reply};
use crate::app::runtime::Start;
use crate::app::task::{Task, Want};
use crate::app::App;
use crate::features::{billing, bots, code, materials, my};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::http::{checked, data, url_of, Exchange, Method};
use crate::shared::infra::secret::Sessions;

pub const VIEWS_TOPIC: &str = "pushbot:views";
const STALE_MS: f64 = 60_000.0;
const GATHER_MS: f64 = 400.0;
const MAX_STEPS: usize = 10;

const USAGE: &str = "ai/usage/summary";

#[derive(Clone, Copy)]
enum Keep {
    Without,
    Only(&'static [&'static str]),
}

const LISTED: &[(&str, Keep)] = &[
    ("me/profile", Keep::Without),
    ("me/settings", Keep::Without),
    ("me/consents", Keep::Without),
    ("me/memories", Keep::Without),
    ("me/memory-topics", Keep::Without),
    ("billing", Keep::Without),
    (USAGE, Keep::Without),
    ("me/code-limits", Keep::Without),
    ("bots", Keep::Without),
    ("bots/*", Keep::Without),
    ("bots/*/routines", Keep::Without),
    ("materials?tab=doc", Keep::Without),
    ("career-evidence", Keep::Without),
    ("applications?limit=50", Keep::Without),
    ("documents/*", Keep::Only(&["id", "title", "applicationId", "applicationIds"])),
    ("applications/*", Keep::Only(&["id", "company", "title"])),
];

const DROPPED: &[&str] = &[
    "email",
    "phone",
    "phoneNumber",
    "contact",
    "contacts",
    "address",
    "birthDate",
    "card",
    "paymentMethod",
    "receipt",
    "receipts",
    "transaction",
    "transactions",
    "invoice",
    "invoices",
    "token",
    "accessToken",
    "refreshToken",
    "secret",
    "apiKey",
    "accountEmail",
    "lastMessage",
    "preview",
    "body",
    "content",
    "sourceText",
];

type Kept = (&'static str, &'static str, fn() -> Value);

const KEPT_SOURCES: &[Kept] = &[
    ("meHomeKept", "meHome", || shapes::MyHomeData::default().to_value()),
    ("meSettingsKept", "meSettings", || shapes::MySettings::default().to_value()),
    ("meProfileKept", "meProfileRead", || shapes::MyProfile::default().to_value()),
    ("meProfilesKept", "meProfiles", || shapes::MyProfileList::default().to_value()),
    ("meMemoriesKept", "meMemories", || shapes::MyMemories::default().to_value()),
    ("meMemoryTopicsKept", "meMemoryTopics", || shapes::MyMemoryTopics::default().to_value()),
    ("meAiTransferKept", "meAiTransfer", || shapes::AiTransferState::default().to_value()),
    ("meBillingKept", "meBillingRead", || shapes::MyBilling::default().to_value()),
    ("mePlansKept", "mePlansRead", || shapes::MyPlans::default().to_value()),
    ("meUsageKept", "meUsage", || shapes::MyUsageSummary::default().to_value()),
    ("codeLimitsKept", "codeLimits", || shapes::CodeLimits::default().to_value()),
    ("botProfileKept", "botProfile", || shapes::ProfileData::default().to_value()),
    ("botRoutinesKept", "botRoutines", || shapes::BotRoutines::default().to_value()),
    ("careerEvidenceKept", "careerEvidence", || shapes::CareerEvidenceList::default().to_value()),
    ("botChoicesKept", "botChoices", || Value::list(vec![])),
];

const KEEP: &str = "keepViews";
const CHANGED: &str = "viewsChanged";

pub const SOURCES: [&str; 17] = [
    KEEP,
    CHANGED,
    "meHomeKept",
    "meSettingsKept",
    "meProfileKept",
    "meProfilesKept",
    "meMemoriesKept",
    "meMemoryTopicsKept",
    "meAiTransferKept",
    "meBillingKept",
    "mePlansKept",
    "meUsageKept",
    "codeLimitsKept",
    "botProfileKept",
    "botRoutinesKept",
    "careerEvidenceKept",
    "botChoicesKept",
];

pub fn owns(source: &str) -> bool {
    source == KEEP
}

#[derive(Debug, Default)]
pub struct Views {
    kept: BTreeMap<String, Entry>,
    removed: BTreeSet<String>,
    changed: bool,
    read: bool,
    sign_in: u64,
    pub revision: u64,
}

impl Views {
    pub fn sync(&mut self, sign_in: u64) {
        if self.sign_in != sign_in {
            self.clear();
            self.sign_in = sign_in;
        }
    }

    fn clear(&mut self) {
        *self = Views {
            sign_in: self.sign_in,
            revision: self.revision + 1,
            ..Views::default()
        };
    }

    pub fn load(&mut self, entries: BTreeMap<String, Entry>) {
        if std::mem::replace(&mut self.read, true) {
            return;
        }
        for (key, entry) in entries {
            if !self.removed.contains(&key) && !self.kept.contains_key(&key) {
                self.kept.insert(key, entry);
                self.revision += 1;
            }
        }
    }

    pub fn for_file(&self, sign_in: u64) -> Option<&BTreeMap<String, Entry>> {
        (self.read && self.sign_in == sign_in).then_some(&self.kept)
    }

    fn put(&mut self, key: String, view: Json, now: f64) {
        self.removed.remove(&key);
        if self.kept.get(&key).is_some_and(|old| old.view == view && now - old.saved_at < STALE_MS) {
            return;
        }
        self.kept.insert(key, Entry { saved_at: now, view });
        self.touch();
    }

    fn remove(&mut self, key: String) {
        self.kept.remove(&key);
        self.removed.insert(key);
        self.touch();
    }

    fn touch(&mut self) {
        self.changed = true;
        self.revision += 1;
    }
}

fn listed(path: &str, query: &[(String, String)]) -> Option<Keep> {
    let full = url_of("", path, query);
    let full = full.trim_start_matches('/');
    let bare = full.split('?').next().unwrap_or_default();
    LISTED.iter().find_map(|(pattern, keep)| {
        let asked = if pattern.contains('?') { full } else { bare };
        let same = pattern.split('/').count() == asked.split('/').count() && pattern.split('/').zip(asked.split('/')).all(|(p, a)| p == "*" || p == a);
        same.then_some(*keep)
    })
}

fn key_of(language: &str, path: &str, query: &[(String, String)]) -> String {
    if path != USAGE {
        return format!("{language} {}", url_of("", path, query));
    }
    let lasting: Vec<_> = query.iter().filter(|(name, _)| name != "from" && name != "to").cloned().collect();
    format!("{language} {}", url_of("", path, &lasting))
}

fn without(value: Json) -> Json {
    match value {
        Json::Array(items) => items.into_iter().map(without).collect(),
        Json::Object(fields) => Json::Object(
            fields
                .into_iter()
                .filter(|(name, _)| !DROPPED.contains(&name.as_str()))
                .map(|(name, item)| (name, without(item)))
                .collect(),
        ),
        other => other,
    }
}

fn trimmed(keep: Keep, value: Json, now: f64) -> Json {
    let value = match (keep, value) {
        (Keep::Only(names), Json::Object(fields)) => Json::Object(fields.into_iter().filter(|(name, _)| names.contains(&name.as_str())).collect()),
        (Keep::Only(_), _) => Json::Null,
        (Keep::Without, value) => value,
    };
    cache::masked(without(value), now)
}

pub fn answered(app: &mut App, exchange: &Exchange, result: Result<Response, ApiFailure>, now: f64) -> Result<Response, ApiFailure> {
    let query = &exchange.options().query;
    let keep = listed(exchange.path(), query)
        .filter(|_| exchange.method() == Method::Get && exchange.options().body_to.is_none() && exchange.sign_in() == app.auth.sessions.sign_in());
    let Some(keep) = keep else { return result };
    let key = key_of(&app.language, exchange.path(), query);
    let views = app.views();
    match &result {
        Ok(response) => {
            if let Ok(Some(value)) = data(response) {
                views.put(key, trimmed(keep, value, now), now);
            }
        }
        Err(failure) if failure.status == 401 => views.clear(),
        Err(failure) if matches!(failure.status, 403 | 404) => views.remove(key),
        Err(_) => {}
    }
    result
}

pub(crate) fn done(task: &mut Task, app: &mut App, store: &mut Store, now: f64, exchange: &Exchange, result: Result<Response, ApiFailure>) -> Want {
    let result = answered(app, exchange, result, now);
    task.resume(app, store, now, Got::Api(result))
}

fn kept_response(app: &App, method: Method, path: &str, query: &[(String, String)]) -> Option<Response> {
    let entry = app
        .library
        .views
        .kept
        .get(&key_of(&app.language, path, query))
        .filter(|_| method == Method::Get)?;
    Some(Response {
        status: 200,
        headers: vec![],
        body: json!({ "data": entry.view }).to_string().into_bytes(),
    })
}

fn not_kept() -> Result<Response, ApiFailure> {
    checked(Response {
        status: 404,
        headers: vec![],
        body: vec![],
    })
}

fn steps(app: &mut App, store: &mut Store, source: &str, args: &[Value]) -> Option<Value> {
    let start = my::start(app, store, source, args)
        .or_else(|| billing::start(app, store, source, args))
        .or_else(|| code::start(app, store, source, args))
        .or_else(|| bots::start(app, store, source, args))
        .or_else(|| materials::flow(source, args).map(|flow| Ok(Start::Flow(flow))))?
        .ok()?;
    let mut flow = match start {
        Start::Now(value) => return Some(value),
        Start::Flow(flow) => flow,
    };
    let now = crate::app::runtime::now(store);
    let mut got = Got::Start;
    for _ in 0..MAX_STEPS {
        got = match flow.step(app, store, now, got) {
            Next::Done(Reply::Answer(answer)) => return answer.ok(),
            Next::Need(Need::Api(method, path, options)) => Got::Api(Ok(kept_response(app, method, &path, &options.query)?)),
            Next::Need(Need::All(calls)) => {
                let mut results = Vec::new();
                for (method, path, options) in calls {
                    match kept_response(app, method, &path, &options.query) {
                        Some(response) => results.push(Ok(response)),
                        None if results.is_empty() => return None,
                        None => results.push(not_kept()),
                    }
                }
                Got::All(results)
            }
            Next::Need(Need::Storage(..)) => Got::Storage(Err(String::new())),
            _ => return None,
        };
    }
    None
}

pub fn replayed(app: &mut App, store: &mut Store, source: &str, args: &[Value]) -> Option<Value> {
    let (user, paid) = (app.user_id.clone(), app.billing.paid_plan_in);
    let value = steps(app, store, source, args);
    app.user_id = user;
    app.billing.paid_plan_in = paid;
    value
}

#[derive(Default)]
enum Stage {
    #[default]
    Wait,
    Read,
    Reading,
    Writing,
}

#[derive(Default)]
struct Writer {
    stage: Stage,
    cache: CacheRead,
}

impl Flow for Writer {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        let done = || Next::Done(Reply::Answer(Ok(shapes::Done { ok: true }.to_value())));
        match self.stage {
            Stage::Wait => {
                self.stage = Stage::Read;
                if app.web {
                    return self.step(app, store, now, got);
                }
                Next::Need(Need::After(GATHER_MS))
            }
            Stage::Read => {
                if app.user_id.is_empty() && Sessions::load(store).is_none() {
                    return done();
                }
                self.stage = Stage::Reading;
                Next::Need(self.cache.start(app))
            }
            Stage::Reading => {
                if let Some(need) = self.cache.advance(app, now, &got) {
                    return Next::Need(need);
                }
                self.stage = Stage::Writing;
                if !std::mem::take(&mut app.views().changed) {
                    return done();
                }
                self.cache.save_views(app).map_or_else(done, Next::Need)
            }
            Stage::Writing => self.cache.next_write(app).map_or_else(done, Next::Need),
        }
    }
}

pub fn start(app: &mut App, store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    if source == KEEP {
        return Some(Ok(Start::Flow(Box::new(Writer::default()))));
    }
    if source == CHANGED {
        store.observe_topic(VIEWS_TOPIC);
        let views = app.views();
        let revision = if views.changed { views.revision as f64 } else { 0.0 };
        return Some(Ok(Start::Now(shapes::ViewsChanged { revision }.to_value())));
    }
    let (_, inner, empty) = KEPT_SOURCES.iter().find(|(name, ..)| *name == source)?;
    store.observe_topic(VIEWS_TOPIC);
    app.views();
    Some(Ok(Start::Now(replayed(app, store, inner, args).unwrap_or_else(empty))))
}

#[cfg(test)]
mod tests;
