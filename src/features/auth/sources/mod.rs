mod admitted;
pub(crate) use admitted::remember_now;
mod agree_gate;
mod entry;
mod legal;
mod link_country;
mod link_phone;
mod phone_code;
mod push_devices;
mod seat;
mod social;
mod startup;

pub use agree_gate::*;
pub use entry::*;
pub use legal::*;
pub use link_country::*;
pub use link_phone::*;
pub use push_devices::*;
pub use social::*;
pub use startup::*;

use exact_runner::failure::FailureCode;
use exact_runner::StoreError;
use exact_runner::{DataError, Store, Value};
use serde_json::{json, Value as Json};

use crate::app::diagnostics::{AccessPark, SignInLog, StepKind, Tracked};
use crate::app::flow::{PhoneReply, Reply};
use crate::app::runtime::Start;
use crate::app::{App, GATE_TOPIC};
use crate::features::auth::api::Refresher;
use crate::features::auth::{needs_consent, session_end_of, session_ended, Access, Provider};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::api::session::session_of;
use crate::shared::infra::language::app_text;
use crate::shared::infra::secret::Sessions;

pub const SOURCES: [&str; 22] = [
    "access",
    "sendCode",
    "verifyCode",
    "linkPhone",
    "linkCountry",
    "signInWith",
    "agreeTerms",
    "legalDocuments",
    "agreeTermsEarly",
    "termsUpdateSeen",
    "legalLinks",
    "recheck",
    "signOut",
    "openLink",
    "enterInvite",
    "pushRegister",
    "startupPush",
    "legalGate",
    "agreeConsents",
    "aiNotice",
    "dismissConsent",
    "takeRestored",
];

pub fn failed(message: &str) -> DataError {
    DataError::Failed(FailureCode::Error, "DomainError".into(), message.into())
}

fn text(args: &[Value], at: usize) -> String {
    let value = match args.get(at) {
        Some(Value::Option(inner)) => inner.as_deref(),
        other => other,
    };
    value.and_then(Value::as_str).unwrap_or_default().to_string()
}

fn done() -> Value {
    shapes::Done { ok: true }.to_value()
}

fn subscription(value: Option<&Value>) -> Json {
    let value = match value {
        Some(Value::Option(inner)) => inner.as_deref(),
        other => other,
    };
    let Some(s) = value.and_then(shapes::PushSubscription::from_value) else {
        return Json::Null;
    };
    json!({
        "apple": s.apple.map(|a| json!({ "deviceToken": a.device_token, "appId": a.app_id, "installationId": a.installation_id, "environment": a.environment })),
        "android": s.android.map(|a| json!({ "token": a.token, "appId": a.app_id, "installationId": a.installation_id })),
    })
}

fn take_restored(app: &mut App) -> Value {
    let mine = app.auth.restored.take() == Some(app.auth.sessions.sign_in());
    let message = if mine { app_text(app, "auth.restored", &[]) } else { String::new() };
    shapes::RestoredNotice { message }.to_value()
}

pub fn start(app: &mut App, store: &mut Store, source: &str, args: &[Value]) -> Option<Result<Start, DataError>> {
    let flow = |f: Box<dyn crate::app::flow::Flow>| Some(Ok(Start::Flow(f)));
    match source {
        "access" => {
            app.set_client_version(&text(args, 0));
            app.set_build(&text(args, 1));
            app.set_language(&text(args, 2));
            app.set_time_zone(&text(args, 3));
            flow(Box::new(Tracked::<_, AccessPark>::new(startup::AccessAndPhone::default(), StepKind::Access)))
        }
        "startupPush" => flow(Box::new(startup_push())),
        "sendCode" => flow(Box::new(SendCode(text(args, 0)))),
        "verifyCode" => flow(Box::new(VerifyCode {
            phone: text(args, 0),
            code: text(args, 1),
        })),
        "linkPhone" => flow(Box::new(LinkPhone {
            phone: text(args, 0),
            code: text(args, 1),
        })),
        "linkCountry" => flow(Box::new(LinkCountry::new(text(args, 0)))),
        "signInWith" => match Provider::from_name(&text(args, 0)) {
            Some(Provider::Apple) => flow(Box::new(SignInLog::new(AppleSignIn::default()))),
            Some(provider) => flow(Box::new(OAuthSignIn::new(provider))),
            None => Some(Err(failed("unknown sign-in provider"))),
        },
        "agreeTerms" => flow(Box::new(AgreeTerms {
            marketing: args.first().and_then(Value::as_bool).unwrap_or_default(),
            version: text(args, 1),
            retried: args.get(2).and_then(Value::as_bool).unwrap_or_default(),
            country: text(args, 3),
        })),
        "agreeTermsEarly" => flow(Box::new(AgreeTermsEarly(AgreeTerms {
            marketing: false,
            version: text(args, 0),
            retried: args.get(1).and_then(Value::as_bool).unwrap_or_default(),
            country: String::new(),
        }))),
        "termsUpdateSeen" => {
            let version = text(args, 0);
            mark_terms_seen(store, &version);
            Some(Ok(Start::Now(shapes::Done { ok: true }.to_value())))
        }
        "legalDocuments" => flow(Box::new(Legal { language: text(args, 0) })),
        "legalLinks" => flow(Box::new(Links {
            version: text(args, 0),
            asked: false,
        })),
        "signOut" => flow(Box::new(SignOut::default())),
        "takeRestored" => Some(Ok(Start::Now(take_restored(app)))),
        "pushRegister" => {
            let register = Register::new(&mut app.auth, subscription(args.first()));
            flow(Box::new(register))
        }
        "legalGate" => {
            store.observe_topic(GATE_TOPIC);
            let gate = &app.gate;
            Some(Ok(Start::Now(
                shapes::LegalGate {
                    consent_required: gate.consent,
                    terms_required: gate.terms,
                    transfer_update_required: gate.transfer_update,
                    revision: gate.revision as f64,
                }
                .to_value(),
            )))
        }
        "agreeConsents" => flow(Box::new(AgreeGate::new(&text(args, 0)))),
        "aiNotice" => flow(Box::new(AiNotice)),
        "recheck" => {
            recheck(&mut app.auth);
            Some(Ok(Start::Now(done())))
        }
        "openLink" => Some(
            open_link(&mut app.auth, store, &text(args, 0))
                .map(|path| Start::Now(shapes::Opened { path }.to_value()))
                .ok_or_else(|| failed("URIError: URI malformed")),
        ),
        "enterInvite" => {
            let entered = enter_invite(&mut app.auth, store, &text(args, 0)).is_some();
            Some(Ok(Start::Now(shapes::Done { ok: entered }.to_value())))
        }
        _ => None,
    }
}

fn access_shape(access: Access) -> Value {
    let kind = match access.kind.as_str() {
        "admitted" => shapes::AccessKind::Admitted,
        "waiting" => shapes::AccessKind::Waiting,
        _ => shapes::AccessKind::SignedOut,
    };
    shapes::Access {
        kind,
        step: access.step.as_str().into(),
        invite_failed: access.invite_failed,
        session_end_reason: access.session_end.map(|end| end.as_str().into()),
        terms_version: (!access.terms_version.is_empty()).then_some(access.terms_version),
        unconfirmed: access.unconfirmed.then_some(true),
    }
    .to_value()
}

fn phone_shape(reply: PhoneReply) -> Value {
    shapes::PhoneReply {
        ok: reply.ok,
        kind: reply.kind.into(),
        message: reply.message,
        retry_after_sec: reply.retry_after_sec,
    }
    .to_value()
}

fn or_failed<T>(result: Result<T, ApiFailure>) -> Result<T, DataError> {
    result.map_err(|f| failed(&f.message))
}

fn push_failed(failure: &ApiFailure) -> DataError {
    let stage = failure.details.as_ref().and_then(|d| d.get("stage")).and_then(Json::as_str);
    let reason = stage.map(|stage| format!("{stage} {}", failure.code)).unwrap_or_else(|| "DomainError".into());
    DataError::Failed(FailureCode::Error, failure.log_reason(), reason)
}

pub fn shape(reply: Reply) -> Result<Value, DataError> {
    match reply {
        Reply::Access(access) => match access {
            Ok(value) => Ok(access_shape(value)),
            Err(failure) if failure.kind == ErrorKind::Unauthorized => Ok(access_shape(session_ended(session_end_of(&failure.code)))),
            Err(failure) if failure.is_terms_required() => Ok(access_shape(needs_consent())),
            Err(failure) => Err(failed(&failure.message)),
        },
        Reply::Phone(phone) => Ok(phone_shape(phone)),
        Reply::Agreed { ok, message, retry } => Ok(shapes::AgreeReply { ok, message, retry }.to_value()),
        Reply::SignedOut => Ok(done()),
        Reply::Registered(token) => token
            .map(|token| shapes::PushRegistered { token }.to_value())
            .map_err(|failure| push_failed(&failure)),
        Reply::Released(_) | Reply::Granted(_) | Reply::Settled(_) => Ok(done()),
        Reply::Answer(answer) => or_failed(answer),
    }
}

#[cfg(test)]
mod parity;
#[cfg(test)]
mod tests;

pub struct Auth {
    pub sessions: Sessions,
    pub refresher: Refresher,
    pub entry: Entry,
    pub legal: Option<(serde_json::Value, Option<f64>)>,
    pub push: PushDevices,
    pub base: String,
    pub profile_default_pending: bool,
    pub held: Option<seat::Held>,
    pub seat_at_terms: Option<Json>,
    pub redeem_next: Option<Json>,
    pub restored: Option<u64>,
    keys: Box<dyn FnMut(&Store) -> String + Send>,
}

impl Auth {
    pub fn new(base: impl Into<String>, keys: impl FnMut(&Store) -> String + Send + 'static) -> Auth {
        Auth {
            sessions: Sessions::default(),
            refresher: Refresher::default(),
            entry: Entry::default(),
            legal: None,
            push: PushDevices::default(),
            base: base.into(),
            profile_default_pending: false,
            held: None,
            seat_at_terms: None,
            redeem_next: None,
            restored: None,
            keys: Box::new(keys),
        }
    }

    pub fn save_sign_in(&mut self, store: &mut Store, value: Result<Json, ApiFailure>, now: f64) -> Result<Result<(), StoreError>, ApiFailure> {
        let restored = matches!(&value, Ok(v) if v["restored"] == true);
        let saved = value.and_then(|v| session_of(&v, now)).map(|session| self.sessions.save(store, &session));
        if matches!(saved, Ok(Ok(()))) {
            self.restored = restored.then(|| self.sessions.sign_in());
        }
        saved
    }

    pub fn key(&mut self, store: &Store) -> String {
        (self.keys)(store)
    }
}
