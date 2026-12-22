use exact_runner::Store;
use serde_json::Value;

use super::docs::current_revision;
use crate::app::flow::{data_of, Flow, Got, Next, Reply};
use crate::app::App;
use crate::features::materials::api::{get_document, get_version_diff, get_versions, post_version_restore, version_diff, version_list};
use crate::features::materials::constants::REVISION_CONFLICT;
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{malformed_failure, ApiFailure};

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_default().to_string()
}

fn answer(v: impl ContractValue) -> Next {
    Next::Done(Reply::Answer(Ok(v.to_value())))
}

fn failed(failure: ApiFailure) -> Next {
    Next::Done(Reply::Answer(Err(failure)))
}

pub struct Versions {
    id: String,
}

impl Versions {
    pub fn new(id: &str) -> Versions {
        Versions { id: id.into() }
    }
}

impl Flow for Versions {
    fn step(&mut self, app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        if got == Got::Start {
            return get_versions(&self.id);
        }
        match data_of(got) {
            Ok(v) => {
                let list = version_list(&v.unwrap_or(Value::Null), app.time_zone(store));
                answer(shapes::DocVersionList {
                    state: list.state,
                    rows: list
                        .rows
                        .into_iter()
                        .map(|r| shapes::DocVersionRow {
                            id: r.id,
                            number: r.number,
                            note: r.note,
                            created_at: r.created_at,
                            latest: r.latest,
                        })
                        .collect(),
                })
            }
            Err(f) => failed(f),
        }
    }
}

pub struct Compare {
    id: String,
    version_id: String,
    step: u8,
}

impl Compare {
    pub fn new(id: &str, version_id: &str) -> Compare {
        Compare {
            id: id.into(),
            version_id: version_id.into(),
            step: 0,
        }
    }
}

impl Flow for Compare {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if got == Got::Start {
            self.step = 1;
            return get_document(&self.id);
        }
        if self.step == 1 {
            self.step = 2;
            return match data_of(got) {
                Ok(doc) => {
                    let doc = doc.unwrap_or_default();
                    let mut latest = text(&doc, "latestVersionId");
                    if latest.is_empty() {
                        latest = self.version_id.clone();
                    }
                    get_version_diff(&self.id, &latest, &self.version_id)
                }
                Err(f) => failed(f),
            };
        }
        match data_of(got) {
            Ok(v) => match version_diff(&v.unwrap_or_default()) {
                Some(diff) => answer(shapes::VersionDiffView {
                    state: "list".into(),
                    from_number: diff.from_number,
                    to_number: diff.to_number,
                    added: diff.added,
                    removed: diff.removed,
                    lines: diff
                        .lines
                        .into_iter()
                        .map(|line| shapes::VersionDiffLine {
                            sign: line.sign,
                            text: line.text,
                        })
                        .collect(),
                }),
                None => failed(malformed_failure(200)),
            },
            Err(f) => failed(f),
        }
    }
}

fn restore_error(f: &ApiFailure) -> String {
    f.user_message
        .clone()
        .filter(|m| !m.is_empty())
        .or_else(|| Some(f.message.clone()).filter(|m| !m.is_empty()))
        .unwrap_or_default()
}

fn restored() -> Next {
    answer(shapes::RestoreReply {
        ok: true,
        error: String::new(),
    })
}

fn refused(f: &ApiFailure) -> Next {
    answer(shapes::RestoreReply {
        ok: false,
        error: restore_error(f),
    })
}

enum RestoreStep {
    Start,
    Head,
    Write,
    Retry,
}

pub struct Restore {
    id: String,
    version_id: String,
    revision: f64,
    step: RestoreStep,
}

impl Restore {
    pub fn new(id: &str, version_id: &str) -> Restore {
        Restore {
            id: id.into(),
            version_id: version_id.into(),
            revision: f64::NAN,
            step: RestoreStep::Start,
        }
    }
}

impl Flow for Restore {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match std::mem::replace(&mut self.step, RestoreStep::Start) {
            RestoreStep::Start => {
                self.step = RestoreStep::Head;
                get_document(&self.id)
            }
            RestoreStep::Head => match data_of(got) {
                Ok(doc) => {
                    self.revision = doc.unwrap_or_default().get("revision").and_then(Value::as_f64).unwrap_or(f64::NAN);
                    self.step = RestoreStep::Write;
                    post_version_restore(&self.id, &self.version_id, self.revision)
                }
                Err(f) => failed(f),
            },
            RestoreStep::Write => match data_of(got) {
                Ok(_) => restored(),
                Err(f) => {
                    let current = current_revision(&f);
                    if f.code == REVISION_CONFLICT && current.is_finite() && current.fract() == 0.0 && current != self.revision {
                        self.revision = current;
                        self.step = RestoreStep::Retry;
                        post_version_restore(&self.id, &self.version_id, current)
                    } else {
                        refused(&f)
                    }
                }
            },
            RestoreStep::Retry => match data_of(got) {
                Ok(_) => restored(),
                Err(f) => refused(&f),
            },
        }
    }
}
