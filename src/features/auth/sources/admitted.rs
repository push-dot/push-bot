use exact_runner::Store;
use serde_json::{json, Value};

use super::AccessFlow;
use crate::app::flow::{Flow, Got, Next, Reply};
use crate::app::App;
use crate::features::auth::{access_of, session_end_of, session_ended, Access, AccessKind, BotAccessStatus};
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::infra::constants::ADMITTED_SECRET;
use crate::shared::infra::secret::{forget_account_marks, kept, Sessions};

fn fits(app: &App, store: &Store, terms: &str) -> Option<Value> {
    let user = Sessions::load(store)?.user_id;
    (!user.is_empty()).then(|| json!({ "user": user, "version": app.version, "build": app.build, "locale": app.language, "terms": terms }))
}

pub(super) fn recall(app: &App, store: &Store) -> Option<Access> {
    let record: Value = serde_json::from_str(&kept(store, ADMITTED_SECRET)?).ok()?;
    let terms = record.get("terms")?.as_str()?;
    if fits(app, store, terms)? != record {
        return None;
    }
    let mut access = access_of(BotAccessStatus::Admitted, false);
    access.terms_version = terms.into();
    access.unconfirmed = true;
    Some(access)
}

pub(super) fn remember(app: &App, store: &mut Store, access: &Access) {
    if access.unconfirmed {
        return;
    }
    if access.kind != AccessKind::Admitted {
        let _ = store.forget(ADMITTED_SECRET);
        return;
    }
    let Some(record) = fits(app, store, &access.terms_version).map(|record| record.to_string()) else {
        return;
    };
    let held = kept(store, ADMITTED_SECRET);
    let at_launch = app.auth.sessions.sign_in() == 0;
    if held.is_none() || (at_launch && held.as_deref() != Some(record.as_str())) {
        let _ = store.set(ADMITTED_SECRET, &record);
    }
}

pub(crate) fn remember_now(app: &App, store: &mut Store) {
    let entry = &app.auth.entry;
    if entry.sign_in != app.auth.sessions.sign_in() || !entry.admitted || entry.terms_valid != Some(true) {
        return;
    }
    let mut access = access_of(BotAccessStatus::Admitted, false);
    access.terms_version = entry.terms_version.clone();
    remember(app, store, &access);
}

pub(super) fn unanswered(failure: &ApiFailure) -> bool {
    matches!(failure.kind, ErrorKind::Network | ErrorKind::Server)
}

impl Flow for AccessFlow {
    fn step(&mut self, app: &mut App, store: &mut Store, now: f64, got: Got) -> Next {
        match self.ask(app, store, now, got) {
            Next::Done(Reply::Access(Ok(access))) => {
                remember(app, store, &access);
                Next::Done(Reply::Access(Ok(access)))
            }
            Next::Done(Reply::Access(Err(failure))) if unanswered(&failure) => Next::Done(Reply::Access(recall(app, store).ok_or(failure))),
            next => next,
        }
    }
}

pub(super) fn signed_out_on_unauthorized(failure: &ApiFailure) -> Option<Access> {
    (failure.kind == ErrorKind::Unauthorized).then(|| session_ended(session_end_of(&failure.code)))
}

pub(super) fn drop_unauthorized(user_id: &mut String, store: &mut Store, failure: &ApiFailure) -> Option<Access> {
    let next = signed_out_on_unauthorized(failure)?;
    user_id.clear();
    forget_account_marks(store);
    Some(next)
}

pub(super) fn terms_version_of(consents: &Value) -> String {
    consents
        .get("terms")
        .and_then(|terms| terms.get("version"))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}
