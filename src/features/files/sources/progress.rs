use exact_runner::{Outcome, Request, Store};
use serde_json::json;

use super::{answer, SCAN_TOPIC};
use crate::app::flow::{Flow, Got, Need, Next};
use crate::app::App;
use crate::shapes;

pub struct Progress;

impl Flow for Progress {
    fn step(&mut self, _app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => {
                store.observe_topic(SCAN_TOPIC);
                Next::Need(Need::Native(Request::native(br#"{"op":"scanState"}"#.to_vec())))
            }
            Got::Native(Outcome::Response(response)) if response.status == 200 => {
                let value: serde_json::Value = serde_json::from_slice(&response.body).unwrap_or_default();
                answer(shapes::ScanProgress {
                    id: value.get("id").and_then(serde_json::Value::as_str).unwrap_or_default().to_string(),
                    running: value.get("running").and_then(serde_json::Value::as_bool).unwrap_or_default(),
                    page: value.get("page").and_then(serde_json::Value::as_f64).unwrap_or_default(),
                    total: value.get("total").and_then(serde_json::Value::as_f64).unwrap_or_default(),
                })
            }
            _ => answer(shapes::ScanProgress {
                id: String::new(),
                running: false,
                page: 0.0,
                total: 0.0,
            }),
        }
    }
}

pub struct CancelScan {
    id: String,
}

impl CancelScan {
    pub fn new(id: String) -> CancelScan {
        CancelScan { id }
    }
}

impl Flow for CancelScan {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => Next::Need(Need::Native(Request::native(
                json!({ "op": "cancelScan", "id": self.id }).to_string().into_bytes(),
            ))),
            _ => answer(shapes::Done { ok: true }),
        }
    }
}
