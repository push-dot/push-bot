use exact_runner::Store;
use serde_json::json;

use super::Upload;
use crate::app::flow::{Flow, Got, Next, Reply};
use crate::app::App;
use crate::features::files::{native_json, native_op, SCAN_TOPIC};
use crate::shapes::{self, ContractValue};

pub struct ReadingProgress {
    pub id: String,
}

impl Flow for ReadingProgress {
    fn step(&mut self, _app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        if matches!(got, Got::Start) && !self.id.is_empty() {
            store.observe_topic(SCAN_TOPIC);
            return Next::Need(native_op(json!({ "op": "scanState", "id": self.id })));
        }
        let value = native_json(got).unwrap_or_default();
        let number = |key: &str| value.get(key).and_then(serde_json::Value::as_f64).unwrap_or_default();
        let progress = shapes::ScanProgress {
            id: value.get("id").and_then(serde_json::Value::as_str).unwrap_or_default().to_string(),
            running: value.get("running").and_then(serde_json::Value::as_bool).unwrap_or_default(),
            page: number("page"),
            total: number("total"),
        };
        Next::Done(Reply::Answer(Ok(progress.to_value())))
    }
}

pub struct CancelReading {
    pub id: String,
}

impl Flow for CancelReading {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if matches!(got, Got::Start) && app.code().cancel_reading(&self.id) {
            return Next::Need(native_op(json!({ "op": "cancelScan", "id": self.id })));
        }
        Next::Done(Reply::Answer(Ok(shapes::Done { ok: true }.to_value())))
    }
}

pub struct DropPicked {
    upload: Option<Upload>,
    path: String,
    held: Option<shapes::CodeUpload>,
}

fn dropped() -> Reply {
    Reply::Answer(Ok(shapes::Done { ok: true }.to_value()))
}

impl DropPicked {
    pub fn after(upload: Upload) -> DropPicked {
        DropPicked {
            path: upload.path.clone(),
            upload: Some(upload),
            held: None,
        }
    }

    pub fn only(path: &str) -> DropPicked {
        DropPicked {
            upload: None,
            path: path.into(),
            held: None,
        }
    }

    fn picked(&self) -> bool {
        self.path.starts_with("app:/tmp/picked/")
    }

    fn delete(&self) -> Next {
        Next::Need(native_op(json!({ "op": "deleteTemp", "path": self.path })))
    }
}

impl Flow for DropPicked {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        if let Some(done) = self.held.take() {
            return Next::Done(Reply::Answer(Ok(done.to_value())));
        }
        let Some(upload) = self.upload.as_mut() else {
            return match got {
                Got::Start if self.picked() => self.delete(),
                _ => Next::Done(dropped()),
            };
        };
        match upload.step(app, store, now, got) {
            Next::Done(Reply::Answer(Ok(value))) if self.picked() => match shapes::CodeUpload::from_value(&value) {
                Some(done) => {
                    self.held = Some(done);
                    self.upload = None;
                    self.delete()
                }
                None => Next::Done(Reply::Answer(Ok(value))),
            },
            next => next,
        }
    }

    fn cancel(&mut self, app: &mut App) {
        if let Some(upload) = self.upload.as_mut() {
            upload.cancel(app);
        }
    }
}
