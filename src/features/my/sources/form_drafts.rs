use std::hash::{DefaultHasher, Hash, Hasher};

use exact_runner::{Store, Value};
use serde_json::{json, Map, Value as Json};

use crate::app::drafts::{Claim, DIR, MAX_DRAFT_CHARS};
use crate::app::flow::{Flow, Got, Need, Next, Reply};
use crate::app::App;
use crate::shapes::{self, ContractValue};
use crate::shared::utils::constants::DAY_MS;
use crate::shared::utils::sensitive::mask;
use crate::shared::utils::text::encode_uri_component;

#[macro_export]
macro_rules! form_draft_names {
    ( $($before:expr),* , ; $($after:expr),* $(,)? ) => {
        &[
            $($before,)*
            "meSaveCareers",
            "formDraft",
            "careerDraft",
            "formKeepDraft",
            "careerKeepDraft",
            "formPruneDrafts",
            $($after,)*
        ]
    };
}

const KEEP_MS: f64 = 7.0 * DAY_MS;
const CAREER: &str = "career";
const MEMORY: &str = "memory:";

type Rows = Vec<Vec<String>>;

#[derive(Debug)]
enum Ask {
    Text { key: String, base: Rows },
    Careers { base: Rows },
    Keep { key: String, value: Rows, base: Rows },
    Prune { keep: Vec<String> },
}

#[derive(Debug)]
enum Stage {
    Start,
    Claim(Claim),
    Read,
    Write(Map<String, Json>),
}

#[derive(Debug)]
pub struct FormDrafts {
    ask: Ask,
    stage: Stage,
    user: String,
}

fn hash_of(rows: &Rows) -> String {
    let mut hasher = DefaultHasher::new();
    rows.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

fn path(user: &str) -> String {
    format!("{DIR}/{}.forms.json", encode_uri_component(user))
}

fn entries_of(got: &Got, user: &str) -> Map<String, Json> {
    let Got::Storage(Ok(value)) = got else {
        return Map::new();
    };
    value
        .get("base64")
        .and_then(Json::as_str)
        .and_then(exact_runner::agent::unbase64)
        .and_then(|bytes| serde_json::from_slice::<Json>(&bytes).ok())
        .filter(|file| file.get("userId").and_then(Json::as_str) == Some(user))
        .and_then(|file| file.get("entries")?.as_object().cloned())
        .unwrap_or_default()
}

fn found(entries: &Map<String, Json>, key: &str, base: &Rows) -> Option<(Rows, bool)> {
    let entry = entries.get(key)?;
    let rows: Rows = serde_json::from_value(entry.get("rows")?.clone()).ok()?;
    let stale = entry.get("base")?.as_str()? != hash_of(base);
    (&rows != base).then_some((rows, stale))
}

fn career_of(row: &[String]) -> Option<shapes::MyCareerDraft> {
    let [key, company, role, start, end, current, description] = row else {
        return None;
    };
    Some(shapes::MyCareerDraft {
        key: key.clone(),
        company: company.clone(),
        role: role.clone(),
        start: start.clone(),
        end: end.clone(),
        current: !current.is_empty(),
        description: description.clone(),
    })
}

impl FormDrafts {
    fn new(ask: Ask) -> FormDrafts {
        FormDrafts {
            ask,
            stage: Stage::Start,
            user: String::new(),
        }
    }

    fn empty(&self) -> Value {
        match self.ask {
            Ask::Text { .. } => shapes::FormDraft::default().to_value(),
            Ask::Careers { .. } => shapes::CareerFormDraft::default().to_value(),
            Ask::Keep { .. } | Ask::Prune { .. } => shapes::Done { ok: false }.to_value(),
        }
    }

    fn apply(&self, entries: &mut Map<String, Json>, now: f64) -> Value {
        entries.retain(|_, entry| entry.get("at").and_then(Json::as_f64).is_some_and(|at| now - at < KEEP_MS));
        match &self.ask {
            Ask::Text { key, base } => match found(entries, key, base) {
                Some((mut rows, stale)) => shapes::FormDraft {
                    found: true,
                    stale,
                    fields: rows.pop().unwrap_or_default(),
                }
                .to_value(),
                None => self.empty(),
            },
            Ask::Careers { base } => match found(entries, CAREER, base) {
                Some((rows, stale)) => shapes::CareerFormDraft {
                    found: true,
                    stale,
                    items: rows.iter().filter_map(|row| career_of(row)).collect(),
                }
                .to_value(),
                None => self.empty(),
            },
            Ask::Keep { key, value, base } => {
                if value == base {
                    entries.remove(key);
                } else {
                    let masked: Rows = value
                        .iter()
                        .map(|row| row.iter().map(|text| mask(text, now).text.chars().take(MAX_DRAFT_CHARS).collect()).collect())
                        .collect();
                    entries.insert(key.clone(), json!({ "rows": masked, "base": hash_of(base), "at": now }));
                }
                shapes::Done { ok: true }.to_value()
            }
            Ask::Prune { keep } => {
                entries.retain(|key, _| !key.starts_with(MEMORY) || keep.contains(key));
                shapes::Done { ok: true }.to_value()
            }
        }
    }
}

impl Flow for FormDrafts {
    fn step(&mut self, app: &mut App, _store: &mut Store, now: f64, got: Got) -> Next {
        match &mut self.stage {
            Stage::Start => {
                if app.user_id.is_empty() {
                    return Next::Done(Reply::Answer(Ok(self.empty())));
                }
                self.user = app.user_id.clone();
                let (claim, need) = Claim::new(&self.user);
                self.stage = Stage::Claim(claim);
                Next::Need(need)
            }
            Stage::Claim(claim) => match claim.step(&got) {
                Some(need) => Next::Need(need),
                None => {
                    self.stage = Stage::Read;
                    Next::Need(Need::Storage("fs.readFile", json!({ "path": path(&self.user) })))
                }
            },
            Stage::Read => {
                let mut entries = entries_of(&got, &self.user);
                let before = entries.clone();
                let reply = self.apply(&mut entries, now);
                if entries == before {
                    return Next::Done(Reply::Answer(Ok(reply)));
                }
                self.stage = Stage::Write(entries.clone());
                let file = json!({ "userId": self.user, "entries": entries }).to_string();
                Next::Need(Need::Storage("fs.atomicWriteFile", json!({ "path": path(&self.user), "text": file })))
            }
            Stage::Write(kept) => {
                let mut kept = std::mem::take(kept);
                Next::Done(Reply::Answer(Ok(self.apply(&mut kept, now))))
            }
        }
    }
}

fn strings(value: Option<&Value>) -> Vec<String> {
    match value {
        Some(Value::List(items)) => items.iter().filter_map(|item| item.as_str().map(str::to_string)).collect(),
        _ => Vec::new(),
    }
}

fn careers(value: Option<&Value>) -> Rows {
    let Some(Value::List(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(shapes::MyCareerDraft::from_value)
        .map(|d| {
            let current = if d.current { "1" } else { "" };
            vec![d.key, d.company, d.role, d.start, d.end, current.into(), d.description]
        })
        .collect()
}

pub fn start(source: &str, args: &[Value]) -> Option<FormDrafts> {
    let text = |at: usize| args.get(at).and_then(Value::as_str).unwrap_or_default().to_string();
    let ask = match source {
        "formDraft" => Ask::Text {
            key: text(0),
            base: vec![strings(args.get(1))],
        },
        "careerDraft" => Ask::Careers { base: careers(args.first()) },
        "formKeepDraft" => Ask::Keep {
            key: text(0),
            value: vec![strings(args.get(1))],
            base: vec![strings(args.get(2))],
        },
        "careerKeepDraft" => Ask::Keep {
            key: CAREER.into(),
            value: careers(args.first()),
            base: careers(args.get(1)),
        },
        "formPruneDrafts" => Ask::Prune { keep: strings(args.first()) },
        _ => return None,
    };
    Some(FormDrafts::new(ask))
}

#[cfg(test)]
#[path = "form_drafts_tests.rs"]
mod tests;
