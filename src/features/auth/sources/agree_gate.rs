use exact_runner::Store;
use serde_json::Value;

use crate::app::flow::{data_of, Flow, Got, Next, Reply};
use crate::app::App;
use crate::features::auth::api::{allow_read_files, get_consents, put_consents};
use crate::shapes::{self, ContractValue};

#[derive(Debug)]
pub struct AgreeGate {
    saved: bool,
    version: String,
}

impl AgreeGate {
    pub fn new(version: &str) -> AgreeGate {
        AgreeGate {
            saved: false,
            version: crate::shared::api::contract::read::known_notice(version).into(),
        }
    }
}

#[derive(Debug)]
pub struct AiNotice;

impl Flow for AiNotice {
    fn step(&mut self, _app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        if got == Got::Start {
            return get_consents();
        }
        match data_of(got) {
            Ok(value) => {
                let consents = value.unwrap_or(Value::Null);
                Next::Done(Reply::Answer(Ok(shapes::AiNotice {
                    version: crate::shared::api::contract::read::notice_version(&consents).into(),
                    offered: crate::shared::api::contract::read::update_offered(&consents),
                }
                .to_value())))
            }
            Err(failure) => Next::Done(Reply::Answer(Err(failure))),
        }
    }
}

impl Flow for AgreeGate {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        let done = |ok: bool| Next::Done(Reply::Answer(Ok(shapes::Done { ok }.to_value())));
        if got == Got::Start {
            return put_consents(true, &self.version);
        }
        if data_of(got).is_err() {
            return done(false);
        }
        if !self.saved {
            self.saved = true;
            return allow_read_files();
        }
        app.gate.clear_consent();
        done(true)
    }
}
