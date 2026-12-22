use exact_data::auth::{open_auth_session, reply as auth_reply};
use exact_data::crypto::{base64url, random_bytes};
use exact_runner::{Store, Value};
use serde_json::Value as Json;

use super::consent::consent_is_current;
use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::steps::Fetched;
use crate::app::App;
use crate::features::auth::{callback_code, pkce_challenge};
use crate::features::my::api::{post_google_complete, post_google_connect, post_google_sync, GOOGLE_REDIRECT_URI};
use crate::features::my::{CONNECTION_CONSENT_NEEDED_TEXT, CONNECTION_CONSENT_REQUIRED, CONNECTION_CONSENT_TEXT};
use crate::shapes::{self, ContractValue};
use crate::shared::infra::language::app_text;
use crate::shared::utils::catalog::catalog_text;

pub const RECONNECT_FAILED: &str = "my.google.reconnectFailed";
pub const DISCONNECT_FAILED: &str = "my.google.disconnectFailed";

fn reply_value(app: &App, ok: bool, sync_failed: bool, sync_reauth: bool, consent: bool, consent_current: bool) -> Value {
    let error = if consent {
        if consent_current {
            app_text(app, CONNECTION_CONSENT_NEEDED_TEXT, &[])
        } else {
            app_text(app, CONNECTION_CONSENT_TEXT, &[])
        }
    } else if ok {
        String::new()
    } else {
        app_text(app, RECONNECT_FAILED, &[])
    };
    shapes::GoogleLinkReply {
        ok,
        error,
        sync_failed,
        sync_reauth,
    }
    .to_value()
}

fn done(app: &App, ok: bool, sync_failed: bool, sync_reauth: bool, consent: bool, consent_current: bool) -> Next {
    Next::Done(Reply::Answer(Ok(reply_value(app, ok, sync_failed, sync_reauth, consent, consent_current))))
}

fn consent_flags(failure: &crate::shared::api::errors::ApiFailure) -> (bool, bool) {
    let consent = failure.code == CONNECTION_CONSENT_REQUIRED;
    (consent, consent && consent_is_current(failure))
}

pub fn sync_value(got: Fetched) -> Value {
    match got {
        Ok(_) => shapes::GoogleSyncReply {
            ok: true,
            reauth: false,
            consent_required: false,
            consent_current: false,
        }
        .to_value(),
        Err(failure) => {
            let consent = failure.code == CONNECTION_CONSENT_REQUIRED;
            shapes::GoogleSyncReply {
                ok: false,
                reauth: failure.code == "NEEDS_REAUTH",
                consent_required: consent,
                consent_current: consent && consent_is_current(&failure),
            }
            .to_value()
        }
    }
}

pub fn disconnect_value(language: &str, got: Fetched) -> Value {
    match got {
        Ok(_) => shapes::ReplyShapes {
            ok: true,
            error: String::new(),
        }
        .to_value(),
        Err(_) => shapes::ReplyShapes {
            ok: false,
            error: catalog_text(language, DISCONNECT_FAILED, &[]),
        }
        .to_value(),
    }
}

fn query_param(callback: &str, name: &str) -> Option<String> {
    url::Url::parse(callback)
        .ok()?
        .query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
        .filter(|value| !value.is_empty())
}

#[derive(Debug)]
enum Step {
    Start,
    Connecting(String),
    Authorizing { verifier: String, state: String },
    Completing,
    Syncing,
    Done,
}

#[derive(Debug)]
pub struct GoogleReconnect {
    step: Step,
}

impl GoogleReconnect {
    pub fn new() -> GoogleReconnect {
        GoogleReconnect { step: Step::Start }
    }
}

impl Flow for GoogleReconnect {
    fn step(&mut self, _app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        match std::mem::replace(&mut self.step, Step::Done) {
            Step::Start => {
                let mut bytes = [0u8; 32];
                if random_bytes(store, &mut bytes).is_err() {
                    return done(_app, false, false, false, false, false);
                }
                let verifier = base64url(&bytes);
                self.step = Step::Connecting(verifier.clone());
                post_google_connect(&pkce_challenge(&verifier))
            }
            Step::Connecting(verifier) => match data_of(got) {
                Ok(Some(body)) => {
                    let (Some(url), Some(state)) = (body.get("authorizationUrl").and_then(Json::as_str), body.get("state").and_then(Json::as_str)) else {
                        return done(_app, false, false, false, false, false);
                    };
                    self.step = Step::Authorizing {
                        verifier,
                        state: state.to_string(),
                    };
                    Next::Need(Need::Native(open_auth_session(url, GOOGLE_REDIRECT_URI, state, false)))
                }
                Ok(None) => done(_app, false, false, false, false, false),
                Err(failure) => {
                    let (consent, current) = consent_flags(&failure);
                    done(_app, false, false, false, consent, current)
                }
            },
            Step::Authorizing { verifier, state } => match got {
                Got::Native(outcome) => match auth_reply(&outcome) {
                    Ok(callback) => {
                        let (Some(code), Some(returned)) = (callback_code(&callback), query_param(&callback, "state")) else {
                            return done(_app, false, false, false, false, false);
                        };
                        if returned != state {
                            return done(_app, false, false, false, false, false);
                        }
                        self.step = Step::Completing;
                        post_google_complete(&code, &verifier)
                    }
                    Err(_) => done(_app, false, false, false, false, false),
                },
                _ => done(_app, false, false, false, false, false),
            },
            Step::Completing => match data_of(got) {
                Ok(Some(_)) => {
                    self.step = Step::Syncing;
                    post_google_sync()
                }
                Ok(None) => done(_app, false, false, false, false, false),
                Err(failure) => {
                    let (consent, current) = consent_flags(&failure);
                    done(_app, false, false, false, consent, current)
                }
            },
            Step::Syncing => {
                let (sync_failed, sync_reauth, consent, current) = match got {
                    Got::Api(Ok(response)) if (200..300).contains(&response.status) => (false, false, false, false),
                    Got::Api(Err(failure)) => {
                        let (consent, current) = consent_flags(&failure);
                        (true, failure.code == "NEEDS_REAUTH", consent, current)
                    }
                    _ => (true, false, false, false),
                };
                done(_app, true, sync_failed, sync_reauth, consent, current)
            }
            Step::Done => done(_app, false, false, false, false, false),
        }
    }
}

#[cfg(test)]
mod tests {
    use exact_runner::{Outcome, Request, Response};
    use serde_json::json;

    use super::*;
    use crate::app::world::{World, BASE};
    use crate::shared::testing::reply;

    const AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth?client_id=g&state=s1";

    fn callback(status: u16, body: &str) -> Outcome {
        Outcome::Response(Response {
            status,
            headers: vec![],
            body: body.as_bytes().to_vec(),
        })
    }

    fn world(auth: Outcome, complete: Outcome) -> World {
        world_with_sync(auth, complete, reply(202, json!({})))
    }

    fn world_with_sync(auth: Outcome, complete: Outcome, sync: Outcome) -> World {
        World::new(&[], move |r: &Request| {
            let path = r.url.replace(BASE, "");
            Some(if path == "/integrations/google/connect" {
                reply(200, json!({ "data": { "authorizationUrl": AUTHORIZE, "state": "s1", "expiresAt": "x" } }))
            } else if r.is_auth() {
                auth.clone()
            } else if path == "/integrations/google/complete" {
                complete.clone()
            } else if path == "/integrations/google/sync" {
                sync.clone()
            } else {
                reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } }))
            })
        })
    }

    fn answer(reply: Reply) -> (bool, String, bool, bool) {
        let Reply::Answer(Ok(value)) = reply else {
            panic!("expected an answer, got {reply:?}")
        };
        let parsed = crate::shapes::GoogleLinkReply::from_value(&value).expect("reply");
        (parsed.ok, parsed.error, parsed.sync_failed, parsed.sync_reauth)
    }

    fn connected() -> Outcome {
        reply(
            200,
            json!({ "data": {
                "enabled": true,
                "connected": true,
                "scopes": [],
                "gmailStatus": "CONNECTED",
                "calendarStatus": "CONNECTED",
                "needsReauth": false,
                "lastSyncedAt": null
            } }),
        )
    }

    #[test]
    fn a_reconnect_sends_pkce_opens_the_google_callback_and_completes_the_code() {
        let mut world = world(callback(200, "push://integrations/google/callback?code=c1&state=s1"), connected());
        assert_eq!(answer(world.run(GoogleReconnect::new())), (true, String::new(), false, false));
        assert_eq!(
            world.paths(),
            [
                "POST /integrations/google/connect",
                "POST exact-auth:",
                "POST /integrations/google/complete",
                "POST /integrations/google/sync"
            ]
        );
        let connect = &world.calls[0].body;
        assert_eq!(connect["codeChallengeMethod"], "S256");
        assert_eq!(connect["redirectUri"], "push://integrations/google/callback");
        let challenge = connect["codeChallenge"].as_str().unwrap();
        assert_eq!(challenge.len(), 43);
        let auth: Json = world.calls[1].body.clone();
        assert_eq!(auth["url"], AUTHORIZE);
        assert_eq!(auth["callback"], "push://integrations/google/callback");
        assert_eq!(auth["state"], "s1");
        let complete = &world.calls[2].body;
        assert_eq!(complete["integrationCode"], "c1");
        let verifier = complete["codeVerifier"].as_str().unwrap();
        assert_eq!(verifier.len(), 43);
        assert!(verifier.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_eq!(pkce_challenge(verifier), challenge);
    }

    #[test]
    fn a_failed_complete_keeps_the_reauth_state_and_says_to_retry() {
        let mut world = world(
            callback(200, "push://integrations/google/callback?code=c1&state=s1"),
            reply(401, json!({ "error": { "code": "UNAUTHENTICATED", "message": "bad code" } })),
        );
        assert_eq!(
            answer(world.run(GoogleReconnect::new())),
            (false, "연결하지 못했어요. 다시 시도해 주세요.".into(), false, false)
        );
        assert!(world.paths().iter().any(|path| path == "POST /integrations/google/complete"));
    }

    #[test]
    fn a_cancelled_or_mismatched_callback_never_calls_complete() {
        let mut cancelled = world(callback(499, "cancelled"), connected());
        assert_eq!(
            answer(cancelled.run(GoogleReconnect::new())),
            (false, "연결하지 못했어요. 다시 시도해 주세요.".into(), false, false)
        );
        assert!(!cancelled.paths().iter().any(|path| path.ends_with("/complete")));
        let mut mismatched = world(callback(200, "push://integrations/google/callback?code=c1&state=other"), connected());
        assert_eq!(
            answer(mismatched.run(GoogleReconnect::new())),
            (false, "연결하지 못했어요. 다시 시도해 주세요.".into(), false, false)
        );
        assert!(!mismatched.paths().iter().any(|path| path.ends_with("/complete")));
    }

    #[test]
    fn a_sync_failure_still_connects_and_reports_the_import_failure() {
        let mut world = world_with_sync(
            callback(200, "push://integrations/google/callback?code=c1&state=s1"),
            connected(),
            reply(500, json!({ "error": { "code": "INTERNAL", "message": "no" } })),
        );
        assert_eq!(answer(world.run(GoogleReconnect::new())), (true, String::new(), true, false));
        assert_eq!(
            world.paths(),
            [
                "POST /integrations/google/connect",
                "POST exact-auth:",
                "POST /integrations/google/complete",
                "POST /integrations/google/sync"
            ]
        );
    }

    #[test]
    fn a_sync_that_needs_reauth_is_reported_for_the_reconnect_state() {
        let mut world = world_with_sync(
            callback(200, "push://integrations/google/callback?code=c1&state=s1"),
            connected(),
            reply(409, json!({ "error": { "code": "NEEDS_REAUTH", "message": "again" } })),
        );
        assert_eq!(answer(world.run(GoogleReconnect::new())), (true, String::new(), true, true));
    }

    #[test]
    fn sync_and_disconnect_replies_mark_reauth_and_failure() {
        let synced = shapes::GoogleSyncReply::from_value(&sync_value(Ok(None))).unwrap();
        assert!(synced.ok);
        assert!(!synced.reauth);
        let failure = crate::shared::api::errors::failure_from(409, Some(&json!({ "error": { "code": "NEEDS_REAUTH" } })), "");
        let reauth = shapes::GoogleSyncReply::from_value(&sync_value(Err(failure))).unwrap();
        assert!(!reauth.ok);
        assert!(reauth.reauth);

        let disconnected = shapes::ReplyShapes::from_value(&disconnect_value("ko", Ok(None))).unwrap();
        assert!(disconnected.ok);
        let failure = crate::shared::api::errors::failure_from(500, Some(&json!({ "error": { "code": "INTERNAL" } })), "");
        let failed = shapes::ReplyShapes::from_value(&disconnect_value("ko", Err(failure))).unwrap();
        assert!(!failed.ok);
        assert_eq!(failed.error, "Google 연결을 해제하지 못했어요.");
    }

    fn consent_failure() -> crate::shared::api::errors::ApiFailure {
        crate::shared::api::errors::failure_from(
            403,
            Some(&json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "message": "agree", "details": { "service": "google", "version": 1 } } })),
            "",
        )
    }

    #[test]
    fn a_connect_consent_failure_says_the_agreement_text() {
        let mut world = World::new(&[], |r: &Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/google/connect" {
                Some(reply(403, json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "message": "agree" } })))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } })))
            }
        });
        let (ok, error, sync_failed, sync_reauth) = answer(world.run(GoogleReconnect::new()));
        assert!(!ok);
        assert_eq!(error, catalog_text("ko", CONNECTION_CONSENT_NEEDED_TEXT, &[]));
        assert!(!sync_failed);
        assert!(!sync_reauth);
    }

    #[test]
    fn a_complete_consent_failure_says_the_agreement_text() {
        let mut world = world(
            callback(200, "push://integrations/google/callback?code=c1&state=s1"),
            reply(403, json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "message": "agree" } })),
        );
        let (ok, error, _, _) = answer(world.run(GoogleReconnect::new()));
        assert!(!ok);
        assert_eq!(error, catalog_text("ko", CONNECTION_CONSENT_NEEDED_TEXT, &[]));
    }

    #[test]
    fn a_sync_consent_failure_keeps_the_connection_and_says_the_agreement_text() {
        let mut world = world_with_sync(
            callback(200, "push://integrations/google/callback?code=c1&state=s1"),
            connected(),
            reply(403, json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "message": "agree" } })),
        );
        let (ok, error, sync_failed, sync_reauth) = answer(world.run(GoogleReconnect::new()));
        assert!(ok);
        assert_eq!(error, catalog_text("ko", CONNECTION_CONSENT_NEEDED_TEXT, &[]));
        assert!(sync_failed);
        assert!(!sync_reauth);
    }

    #[test]
    fn a_sync_reply_marks_consent_required() {
        let synced = shapes::GoogleSyncReply::from_value(&sync_value(Err(consent_failure()))).unwrap();
        assert!(!synced.ok);
        assert!(!synced.reauth);
        assert!(synced.consent_required);
        let ok = shapes::GoogleSyncReply::from_value(&sync_value(Ok(None))).unwrap();
        assert!(ok.ok);
        assert!(!ok.consent_required);
    }
}
