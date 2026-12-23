use exact_runner::{Store, Value};
use serde_json::Value as Json;

use crate::app::flow::{data_of, Flow, Got, Next, Reply};
use crate::app::{App, ConnectionGrant};
use crate::features::my::api::put_connection_consent;
use crate::features::my::{consent_version_is_current, is_connection_service, CONNECTION_CONSENT_FAILED_TEXT, CONNECTION_CONSENT_TEXT};
use crate::shapes::{self, ContractValue};
use crate::shared::utils::catalog::catalog_text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Start,
    Put,
    Done,
}

#[derive(Debug)]
pub struct ConnectionConsent {
    service: String,
    step: Step,
}

impl ConnectionConsent {
    pub fn new(service: String) -> ConnectionConsent {
        ConnectionConsent { service, step: Step::Start }
    }
}

fn reply(ok: bool, error: String, version_blocked: bool) -> Value {
    shapes::ConnectionConsentReply { ok, error, version_blocked }.to_value()
}

fn done(value: Value) -> Next {
    Next::Done(Reply::Answer(Ok(value)))
}

fn version_blocked(failure: &crate::shared::api::errors::ApiFailure) -> bool {
    failure.code == "VALIDATION_ERROR" && failure.details.as_ref().and_then(|details| details.get("field")).and_then(Json::as_str) == Some("version")
}

impl Flow for ConnectionConsent {
    fn step(&mut self, app: &mut App, _store: &mut Store, _now: f64, got: Got) -> Next {
        match std::mem::replace(&mut self.step, Step::Done) {
            Step::Start => {
                if !is_connection_service(&self.service) {
                    return done(reply(false, String::new(), false));
                }
                self.step = Step::Put;
                put_connection_consent(&self.service, &app.language)
            }
            Step::Put => match data_of(got) {
                Ok(_) => done(reply(true, String::new(), false)),
                Err(failure) => {
                    let blocked = version_blocked(&failure);
                    let error = if blocked {
                        catalog_text(&app.language, CONNECTION_CONSENT_TEXT, &[])
                    } else {
                        failure
                            .user_message
                            .clone()
                            .unwrap_or_else(|| catalog_text(&app.language, CONNECTION_CONSENT_FAILED_TEXT, &[]))
                    };
                    done(reply(false, error, blocked))
                }
            },
            Step::Done => done(reply(false, String::new(), false)),
        }
    }
}

pub fn consent_is_current(failure: &crate::shared::api::errors::ApiFailure) -> bool {
    match failure.details.as_ref().and_then(|details| details.get("version")) {
        None => true,
        Some(Json::String(version)) => consent_version_is_current(version),
        Some(_) => false,
    }
}

pub fn grant_value(app: &mut App) -> Value {
    if app.connection_grant.as_ref().is_some_and(|grant| grant.user_id != app.user_id) {
        app.connection_grant = None;
    }
    match &app.connection_grant {
        Some(grant) => shapes::ConnectionGrant {
            service: grant.service.clone(),
            origin: grant.origin.clone(),
            seq: grant.seq as f64,
        }
        .to_value(),
        None => shapes::ConnectionGrant {
            service: String::new(),
            origin: String::new(),
            seq: 0.0,
        }
        .to_value(),
    }
}

pub fn set_grant(app: &mut App, service: &str, origin: &str) -> Value {
    let valid = (service.is_empty() || is_connection_service(service))
        && (origin.is_empty() || origin == "connections" || origin == "notionPages" || origin == "driveFiles");
    if !valid {
        return shapes::Done { ok: false }.to_value();
    }
    app.connection_grant_seq = app.connection_grant_seq.wrapping_add(1);
    app.connection_grant = Some(ConnectionGrant {
        user_id: app.user_id.clone(),
        service: service.to_string(),
        origin: origin.to_string(),
        seq: app.connection_grant_seq,
    });
    shapes::Done { ok: true }.to_value()
}

pub fn use_grant(app: &mut App, service: &str, origin: &str) -> Value {
    let owner_mismatch = app.connection_grant.as_ref().is_some_and(|grant| grant.user_id != app.user_id);
    if owner_mismatch {
        app.connection_grant = None;
    }
    let matches = app
        .connection_grant
        .as_ref()
        .is_some_and(|grant| grant.user_id == app.user_id && grant.service == service && grant.origin == origin);
    if !matches {
        return shapes::ConnectionGrantUse {
            ok: false,
            service: String::new(),
        }
        .to_value();
    }
    let grant = app.connection_grant.take().expect("matched grant");
    shapes::ConnectionGrantUse {
        ok: true,
        service: grant.service,
    }
    .to_value()
}

pub fn clear_grant(app: &mut App) -> Value {
    app.connection_grant = None;
    shapes::Done { ok: true }.to_value()
}
#[cfg(test)]
mod tests {
    use exact_runner::{Outcome, Request, Response};
    use serde_json::json;

    use super::*;
    use crate::app::world::{World, BASE};
    use crate::shared::api::errors::failure_from;
    use crate::shared::testing::reply;

    fn answer(reply: Reply) -> shapes::ConnectionConsentReply {
        let Reply::Answer(Ok(value)) = reply else {
            panic!("expected an answer, got {reply:?}");
        };
        shapes::ConnectionConsentReply::from_value(&value).expect("consent reply")
    }

    fn world_with(outcome: Outcome) -> World {
        World::new(&[], move |r: &Request| {
            let path = r.url.replace(BASE, "");
            Some(if path == "/me/consents/connections/calendar" {
                outcome.clone()
            } else {
                reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } }))
            })
        })
    }

    #[test]
    fn the_put_carries_version_1_0_and_the_screen_language() {
        for (language, expected) in [("ko", "ko"), ("en", "en")] {
            let mut world = world_with(reply(
                200,
                json!({ "data": { "service": "calendar", "version": "1.0", "language": expected, "agreedAt": "2026-12-23T00:00:00Z" } }),
            ));
            world.app.set_language(language);
            let result = answer(world.run(ConnectionConsent::new("calendar".into())));
            assert!(result.ok);
            assert!(!result.version_blocked);
            assert_eq!(world.paths(), ["PUT /me/consents/connections/calendar"]);
            assert_eq!(world.calls[0].body, json!({ "version": "1.0", "language": expected }));
        }
    }

    #[test]
    fn a_version_validation_error_blocks_the_screen_without_oauth() {
        let mut world = world_with(reply(
            400,
            json!({ "error": { "code": "VALIDATION_ERROR", "message": "old", "details": { "field": "version" } } }),
        ));
        let result = answer(world.run(ConnectionConsent::new("calendar".into())));
        assert!(!result.ok);
        assert!(result.version_blocked);
        assert_eq!(result.error, catalog_text("ko", CONNECTION_CONSENT_TEXT, &[]));
    }

    #[test]
    fn another_put_failure_is_a_normal_retryable_error() {
        let mut world = world_with(reply(500, json!({ "error": { "code": "INTERNAL", "message": "no" } })));
        let result = answer(world.run(ConnectionConsent::new("calendar".into())));
        assert!(!result.ok);
        assert!(!result.version_blocked);
        assert_eq!(result.error, catalog_text("ko", CONNECTION_CONSENT_FAILED_TEXT, &[]));
    }

    #[test]
    fn an_unknown_service_sends_nothing() {
        let mut world = World::new(&[], |_| Some(reply(500, json!({}))));
        let result = answer(world.run(ConnectionConsent::new("gmail".into())));
        assert!(!result.ok);
        assert!(world.paths().is_empty());
    }

    #[test]
    fn a_grant_is_used_once_and_dropped_when_the_account_changes() {
        let mut world = World::new(&[], |_| Some(reply(404, json!({}))));
        world.app.user_id = "user-1".into();
        let set = shapes::Done::from_value(&set_grant(&mut world.app, "calendar", "connections")).unwrap();
        assert!(set.ok);
        let grant = shapes::ConnectionGrant::from_value(&grant_value(&mut world.app)).unwrap();
        assert_eq!(grant.service, "calendar");
        assert_eq!(grant.origin, "connections");
        assert_eq!(grant.seq, 1.0);
        let used = shapes::ConnectionGrantUse::from_value(&use_grant(&mut world.app, "calendar", "connections")).unwrap();
        assert!(used.ok);
        assert_eq!(used.service, "calendar");
        let again = shapes::ConnectionGrantUse::from_value(&use_grant(&mut world.app, "calendar", "connections")).unwrap();
        assert!(!again.ok);

        let set = shapes::Done::from_value(&set_grant(&mut world.app, "notion", "notionPages")).unwrap();
        assert!(set.ok);
        world.app.user_id = "user-2".into();
        let cleared = shapes::ConnectionGrant::from_value(&grant_value(&mut world.app)).unwrap();
        assert_eq!(cleared.seq, 0.0);
        assert_eq!(cleared.service, "");
        let after_change = shapes::ConnectionGrantUse::from_value(&use_grant(&mut world.app, "notion", "notionPages")).unwrap();
        assert!(!after_change.ok);
    }

    #[test]
    fn a_missing_or_current_version_opens_the_screen_and_a_new_one_does_not() {
        let missing = failure_from(403, Some(&json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED" } })), "");
        assert!(consent_is_current(&missing));
        let current = failure_from(
            403,
            Some(&json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "details": { "version": "1.0" } } })),
            "",
        );
        assert!(consent_is_current(&current));
        let next = failure_from(
            403,
            Some(&json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "details": { "version": "2.0" } } })),
            "",
        );
        assert!(!consent_is_current(&next));
        let numeric = failure_from(
            403,
            Some(&json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "details": { "version": 1 } } })),
            "",
        );
        assert!(!consent_is_current(&numeric));
    }
}
