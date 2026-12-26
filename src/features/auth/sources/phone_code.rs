use exact_runner::Store;

use crate::app::flow::{data_of, Flow, Got, Next, PhoneReply, Reply};
use crate::app::App;
use crate::features::auth::api::post_phone_send;
use crate::features::auth::{map_phone_auth_error, phone_failure_line_in, PhoneAuthFailure};
use crate::shared::api::errors::ApiFailure;

pub(super) fn phone_reply(language: &str, failure: &ApiFailure) -> PhoneReply {
    let mapped = map_phone_auth_error(failure);
    PhoneReply {
        ok: false,
        kind: mapped.kind(),
        message: phone_failure_line_in(language, mapped),
        retry_after_sec: if let PhoneAuthFailure::Cooldown(wait) = mapped { wait } else { 0.0 },
    }
}

pub(super) fn ok_reply(retry_after_sec: f64) -> PhoneReply {
    PhoneReply {
        ok: true,
        kind: "ok",
        message: String::new(),
        retry_after_sec,
    }
}

pub struct SendCode(pub String);

impl Flow for SendCode {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match got {
            Got::Start => post_phone_send(&self.0),
            got => Next::Done(Reply::Phone(match data_of(got) {
                Ok(sent) => ok_reply(
                    sent.and_then(|s| s.get("cooldownSeconds").and_then(serde_json::Value::as_f64))
                        .unwrap_or_default(),
                ),
                Err(failure) if map_phone_auth_error(&failure) == PhoneAuthFailure::Taken => PhoneReply {
                    kind: PhoneAuthFailure::Unknown.kind(),
                    message: phone_failure_line_in(&app.language, PhoneAuthFailure::Unknown),
                    ..phone_reply(&app.language, &failure)
                },
                Err(failure) => phone_reply(&app.language, &failure),
            })),
        }
    }
}
