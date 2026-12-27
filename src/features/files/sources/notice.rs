use exact_runner::Store;
use serde_json::{json, Value as Json};

use crate::app::flow::{Flow, Got, Need, Next, Reply};
use crate::app::{drafts, App};
use crate::shapes::{self, ContractValue};
use crate::shared::utils::text::encode_uri_component;

fn path(user: &str) -> String {
    format!("{}/{}.attach-notice.json", drafts::DIR, encode_uri_component(user))
}

fn answer(value: impl ContractValue) -> Next {
    Next::Done(Reply::Answer(Ok(value.to_value())))
}

fn marked(got: &Got, user: &str) -> bool {
    let Got::Storage(Ok(value)) = got else { return false };
    value
        .get("base64")
        .and_then(Json::as_str)
        .and_then(exact_runner::agent::unbase64)
        .and_then(|bytes| serde_json::from_slice::<Json>(&bytes).ok())
        .is_some_and(|file| file.get("userId").and_then(Json::as_str) == Some(user))
}

pub struct Seen;

impl Flow for Seen {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start if !app.user_id.is_empty() => Next::Need(Need::Storage("fs.readFile", json!({ "path": path(&app.user_id) }))),
            got => answer(shapes::AttachNotice {
                seen: marked(&got, &app.user_id),
            }),
        }
    }
}

#[derive(Default)]
pub struct Mark {
    made: bool,
}

impl Flow for Mark {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start if !app.user_id.is_empty() => Next::Need(Need::Storage("fs.mkdir", json!({ "path": drafts::DIR }))),
            Got::Storage(_) if !self.made => {
                self.made = true;
                let text = json!({ "userId": app.user_id }).to_string();
                Next::Need(Need::Storage("fs.atomicWriteFile", json!({ "path": path(&app.user_id), "text": text })))
            }
            _ => answer(shapes::Done { ok: true }),
        }
    }
}
