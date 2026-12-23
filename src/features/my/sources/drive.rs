use exact_data::auth::{open_auth_session, reply as auth_reply};
use exact_data::crypto::{base64url, random_bytes};
use exact_runner::{Store, Value};
use serde_json::Value as Json;

use super::consent::consent_is_current;
use crate::app::flow::{data_of, Flow, Got, Need, Next, Reply};
use crate::app::steps::Fetched;
use crate::app::App;
use crate::features::auth::pkce_challenge;
use crate::features::my::api::{drive_integration, post_drive_connect, post_drive_exchange};
use crate::features::my::{consent_version_is_current, CONNECTION_CONSENT_NEEDED_TEXT, CONNECTION_CONSENT_REQUIRED, CONNECTION_CONSENT_TEXT};
use crate::shapes::{self, ContractValue};
use crate::shared::api::errors::ApiFailure;
use crate::shared::infra::language::app_text;
use crate::shared::utils::catalog::catalog_text;

pub const CALLBACK: &str = "push://integrations/drive/callback";
pub const CONNECT_FAILED: &str = "my.drive.connectFailed";
pub const CONNECT_CANCELLED: &str = "my.drive.connectCancelled";
pub const NO_FILES: &str = "my.drive.noFiles";
pub const TOO_MANY: &str = "my.drive.tooMany";
pub const IMPORT_FAILED: &str = "my.drive.importFailed";
pub const UNSUPPORTED_FILE: &str = "my.drive.unsupportedFile";
pub const FILE_NOT_FOUND: &str = "my.drive.fileNotFound";
pub const REMOVE_FAILED: &str = "my.drive.removeFailed";
pub const DISCONNECT_FAILED: &str = "my.drive.disconnectFailed";

fn text(v: &Json, key: &str) -> String {
    v.get(key).and_then(Json::as_str).unwrap_or_default().to_string()
}

fn reply(ok: bool, error: &str) -> Value {
    shapes::ReplyShapes { ok, error: error.into() }.to_value()
}

fn answer(ok: bool, error: String) -> Next {
    Next::Done(Reply::Answer(Ok(reply(ok, &error))))
}

fn done(app: &App, ok: bool, error_key: &str) -> Next {
    let error = if error_key.is_empty() { String::new() } else { app_text(app, error_key, &[]) };
    answer(ok, error)
}

fn consent_error_text(language: &str, failure: &ApiFailure) -> Option<String> {
    if failure.code != CONNECTION_CONSENT_REQUIRED {
        return None;
    }
    let key = if consent_is_current(failure) {
        CONNECTION_CONSENT_NEEDED_TEXT
    } else {
        CONNECTION_CONSENT_TEXT
    };
    Some(catalog_text(language, key, &[]))
}

fn consent_error(app: &App, failure: &ApiFailure) -> Option<String> {
    consent_error_text(&app.language, failure)
}

fn connect_failed(app: &App, failure: &ApiFailure) -> Next {
    match consent_error(app, failure) {
        Some(error) => answer(false, error),
        None => done(app, false, CONNECT_FAILED),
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

fn reason_key(reason: &str) -> &'static str {
    match reason {
        "too_many_files" => TOO_MANY,
        "no_files" => NO_FILES,
        "authorization_denied" => CONNECT_CANCELLED,
        _ => CONNECT_FAILED,
    }
}

pub fn integration_value(got: Fetched) -> Result<Value, ApiFailure> {
    let mut value = shapes::DriveConnection {
        enabled: false,
        connected: false,
        needs_reauth: false,
        files: Vec::new(),
        consent_required: false,
        consent_version: String::new(),
        consent_current: false,
    };
    match got {
        Ok(Some(body)) => {
            let wire = drive_integration(&body);
            value.enabled = wire.enabled;
            value.connected = wire.connected;
            value.needs_reauth = wire.needs_reauth;
            value.files = wire
                .files
                .into_iter()
                .map(|file| shapes::DriveFile {
                    id: file.id,
                    name: file.name,
                    mime_type: file.mime_type,
                    status: file.status,
                    source_id: file.source_id,
                    picked_at: file.picked_at,
                })
                .collect();
            value.consent_required = wire.consent_required;
            value.consent_version = wire.consent_version;
            value.consent_current = value.consent_required && consent_version_is_current(&value.consent_version);
            Ok(value.to_value())
        }
        Ok(None) => Ok(value.to_value()),
        Err(failure) if failure.status == 404 => Ok(value.to_value()),
        Err(failure) => Err(failure),
    }
}

pub fn import_value(language: &str, got: Fetched) -> Value {
    match got {
        Ok(_) => reply(true, ""),
        Err(failure) => {
            if let Some(error) = consent_error_text(language, &failure) {
                return reply(false, &error);
            }
            let key = match failure.status {
                415 => UNSUPPORTED_FILE,
                404 => FILE_NOT_FOUND,
                _ => IMPORT_FAILED,
            };
            reply(false, &catalog_text(language, key, &[]))
        }
    }
}

pub fn remove_value(language: &str, got: Fetched) -> Value {
    match got {
        Ok(_) => reply(true, ""),
        Err(failure) if failure.status == 404 => reply(true, ""),
        Err(_) => reply(false, &catalog_text(language, REMOVE_FAILED, &[])),
    }
}

pub fn disconnect_value(language: &str, got: Fetched) -> Value {
    match got {
        Ok(_) => reply(true, ""),
        Err(_) => reply(false, &catalog_text(language, DISCONNECT_FAILED, &[])),
    }
}

#[cfg(test)]
mod tests {
    use exact_runner::{Outcome, Request, Response};
    use serde_json::json;

    use super::*;
    use crate::app::world::{World, BASE};
    use crate::shared::api::errors::failure_from;
    use crate::shared::testing::reply;

    const AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth?client_id=g&state=s1";

    fn callback(status: u16, body: &str) -> Outcome {
        Outcome::Response(Response {
            status,
            headers: vec![],
            body: body.as_bytes().to_vec(),
        })
    }

    fn reply_parts(reply: Reply) -> (bool, String) {
        match reply {
            Reply::Answer(Ok(value)) => {
                let parsed = shapes::ReplyShapes::from_value(&value).unwrap();
                (parsed.ok, parsed.error)
            }
            other => panic!("expected an answer, got {other:?}"),
        }
    }

    fn world_with(auth: Outcome, exchange: Outcome) -> World {
        World::new(&crate::app::world::signed_in(), move |r: &Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/drive/connect" {
                Some(reply(
                    200,
                    json!({ "data": { "authorizationUrl": AUTHORIZE, "state": "s1", "expiresAt": "x" } }),
                ))
            } else if r.is_auth() {
                Some(auth.clone())
            } else if path == "/integrations/drive/exchange" {
                Some(exchange.clone())
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } })))
            }
        })
    }

    fn connect_reply(auth: Outcome) -> (bool, String) {
        let mut world = world_with(auth, reply(200, json!({ "data": { "files": [] } })));
        reply_parts(world.run(DriveConnect::new()))
    }

    #[test]
    fn a_missing_or_unplanned_status_route_hides_drive() {
        let missing = shapes::DriveConnection::from_value(&integration_value(Ok(None)).unwrap()).unwrap();
        assert!(!missing.enabled);
        let failure = failure_from(404, Some(&json!({ "error": { "code": "NOT_FOUND" } })), "");
        let hidden = shapes::DriveConnection::from_value(&integration_value(Err(failure)).unwrap()).unwrap();
        assert!(!hidden.enabled);
        assert!(!hidden.connected);
    }

    #[test]
    fn a_failed_status_read_is_not_hidden_as_disabled() {
        let failure = failure_from(500, Some(&json!({ "error": { "code": "INTERNAL" } })), "");
        assert!(integration_value(Err(failure)).is_err());
    }

    #[test]
    fn the_status_carries_files_and_consent() {
        let body = json!({
            "enabled": true,
            "connected": true,
            "needsReauth": false,
            "files": [
                { "id": "f1", "name": "이력서", "mimeType": "text/plain", "status": "READY", "sourceId": "src-1", "pickedAt": "2026-12-23T00:00:00Z" },
                { "id": "f2", "name": "메모", "mimeType": "text/markdown", "status": "IMPORTING", "sourceId": null, "pickedAt": "2026-12-23T00:01:00Z" }
            ],
            "consentRequired": true,
            "consentVersion": "1.0"
        });
        let status = shapes::DriveConnection::from_value(&integration_value(Ok(Some(body))).unwrap()).unwrap();
        assert!(status.enabled);
        assert!(status.connected);
        assert!(status.consent_required);
        assert!(status.consent_current);
        assert_eq!(status.files.len(), 2);
        assert_eq!(status.files[0].id, "f1");
        assert_eq!(status.files[0].source_id, "src-1");
        assert_eq!(status.files[1].status, "IMPORTING");
        assert_eq!(status.files[1].source_id, "");
    }

    #[test]
    fn connect_opens_the_drive_callback_and_exchanges_the_code_with_pkce() {
        let mut world = world_with(
            callback(200, "push://integrations/drive/callback?code=c1&state=s1"),
            reply(200, json!({ "data": { "files": [] } })),
        );
        let (ok, error) = reply_parts(world.run(DriveConnect::new()));
        assert!(ok, "{error}");
        assert_eq!(
            world.paths(),
            ["POST /integrations/drive/connect", "POST exact-auth:", "POST /integrations/drive/exchange"]
        );
        let connect = &world.calls[0].body;
        assert_eq!(connect.as_object().unwrap().len(), 2);
        assert_eq!(connect["redirectUri"], CALLBACK);
        let challenge = connect["codeChallenge"].as_str().unwrap();
        assert_eq!(challenge.len(), 43);
        let auth: Json = world.calls[1].body.clone();
        assert_eq!(auth["url"], AUTHORIZE);
        assert_eq!(auth["callback"], CALLBACK);
        assert_eq!(auth["state"], "s1");
        let exchange = &world.calls[2].body;
        assert_eq!(exchange.as_object().unwrap().len(), 2);
        assert_eq!(exchange["code"], "c1");
        let verifier = exchange["codeVerifier"].as_str().unwrap();
        assert_eq!(verifier.len(), 43);
        assert_eq!(pkce_challenge(verifier), challenge);
    }

    #[test]
    fn callback_errors_use_the_reason_texts_and_unknown_reasons_fail_normally() {
        for (reason, key) in [
            ("too_many_files", TOO_MANY),
            ("no_files", NO_FILES),
            ("authorization_denied", CONNECT_CANCELLED),
            ("exchange_failed", CONNECT_FAILED),
            ("something_new", CONNECT_FAILED),
        ] {
            let url = format!("push://integrations/drive/callback?status=error&reason={reason}&state=s1");
            assert_eq!(connect_reply(callback(200, &url)), (false, catalog_text("ko", key, &[])), "{reason}");
        }
        assert_eq!(
            connect_reply(callback(200, "push://integrations/drive/callback?status=error&state=s1")),
            (false, catalog_text("ko", CONNECT_FAILED, &[]))
        );
    }

    #[test]
    fn a_callback_with_a_missing_or_wrong_state_does_not_exchange() {
        for url in [
            "push://integrations/drive/callback?code=c1",
            "push://integrations/drive/callback?code=c1&state=other",
            "push://integrations/drive/callback?status=error&reason=authorization_denied",
            "push://integrations/drive/callback?status=error&reason=authorization_denied&state=other",
        ] {
            let mut world = world_with(callback(200, url), reply(200, json!({ "data": { "files": [] } })));
            let (ok, error) = reply_parts(world.run(DriveConnect::new()));
            assert!(!ok, "{url}");
            assert_eq!(error, catalog_text("ko", CONNECT_FAILED, &[]), "{url}");
            assert!(!world.paths().iter().any(|path| path.ends_with("/exchange")), "{url}");
        }
    }

    #[test]
    fn a_closed_sign_in_window_changes_nothing_and_shows_no_error() {
        let mut world = world_with(callback(499, "cancelled"), reply(200, json!({ "data": { "files": [] } })));
        let (ok, error) = reply_parts(world.run(DriveConnect::new()));
        assert!(!ok);
        assert_eq!(error, "");
        assert!(!world.paths().iter().any(|path| path.ends_with("/exchange")));
    }

    #[test]
    fn a_callback_without_a_code_does_not_exchange() {
        let mut world = world_with(
            callback(200, "push://integrations/drive/callback?state=s1"),
            reply(200, json!({ "data": { "files": [] } })),
        );
        let (ok, error) = reply_parts(world.run(DriveConnect::new()));
        assert!(!ok);
        assert_eq!(error, catalog_text("ko", CONNECT_FAILED, &[]));
        assert!(!world.paths().iter().any(|path| path.ends_with("/exchange")));
    }

    #[test]
    fn a_connect_consent_failure_says_the_agreement_text() {
        let mut world = World::new(&crate::app::world::signed_in(), |r: &Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/drive/connect" {
                Some(reply(
                    403,
                    json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "message": "agree", "details": { "service": "drive", "version": "1.0" } } }),
                ))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } })))
            }
        });
        let (ok, error) = reply_parts(world.run(DriveConnect::new()));
        assert!(!ok);
        assert_eq!(error, catalog_text("ko", CONNECTION_CONSENT_NEEDED_TEXT, &[]));
    }

    #[test]
    fn a_new_consent_version_says_to_update_the_app() {
        let mut world = World::new(&crate::app::world::signed_in(), |r: &Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/drive/connect" {
                Some(reply(
                    403,
                    json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "message": "agree", "details": { "service": "drive", "version": "2.0" } } }),
                ))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } })))
            }
        });
        let (ok, error) = reply_parts(world.run(DriveConnect::new()));
        assert!(!ok);
        assert_eq!(error, catalog_text("ko", CONNECTION_CONSENT_TEXT, &[]));
    }

    #[test]
    fn import_errors_use_the_file_texts() {
        for (status, key) in [(415, UNSUPPORTED_FILE), (404, FILE_NOT_FOUND), (500, IMPORT_FAILED), (409, IMPORT_FAILED)] {
            let failure = failure_from(status, Some(&json!({ "error": { "code": "X", "message": "x" } })), "");
            let row = shapes::ReplyShapes::from_value(&import_value("ko", Err(failure.clone()))).unwrap();
            assert!(!row.ok, "{status}");
            assert_eq!(row.error, catalog_text("ko", key, &[]), "{status}");
            let en = shapes::ReplyShapes::from_value(&import_value("en", Err(failure))).unwrap();
            assert!(!en.ok, "{status}");
            assert_eq!(en.error, catalog_text("en", key, &[]), "{status}");
        }
        let ok = shapes::ReplyShapes::from_value(&import_value("ko", Ok(None))).unwrap();
        assert!(ok.ok);
    }

    fn run_source(world: &mut World, source: &str, args: &[Value]) -> Value {
        let flow = match crate::features::my::sources::start(&mut world.app, &mut world.store, source, args)
            .unwrap()
            .unwrap()
        {
            crate::app::runtime::Start::Flow(flow) => flow,
            _ => panic!("{source} is a flow"),
        };
        match world.run(crate::app::kit::Boxed(flow)) {
            Reply::Answer(Ok(value)) => value,
            other => panic!("expected an answer, got {other:?}"),
        }
    }

    #[test]
    fn import_remove_and_disconnect_use_the_contract_routes_and_bodies() {
        let mut import = World::new(&crate::app::world::signed_in(), |r: &Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/drive/import" && r.method == "POST" {
                Some(reply(200, json!({ "data": { "sourceId": "s1", "title": "t", "text": "x" } })))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } })))
            }
        });
        let imported = shapes::ReplyShapes::from_value(&run_source(&mut import, "driveImport", &[Value::str("file-1")])).unwrap();
        assert!(imported.ok);
        assert_eq!(import.paths(), ["POST /integrations/drive/import"]);
        assert_eq!(import.calls[0].body, json!({ "fileId": "file-1" }));

        let mut remove = World::new(&crate::app::world::signed_in(), |r: &Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/drive/files/file-1" && r.method == "DELETE" {
                Some(reply(204, json!(null)))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } })))
            }
        });
        let removed = shapes::ReplyShapes::from_value(&run_source(&mut remove, "driveRemoveFile", &[Value::str("file-1")])).unwrap();
        assert!(removed.ok);
        assert_eq!(remove.paths(), ["DELETE /integrations/drive/files/file-1"]);

        let mut disconnect = World::new(&crate::app::world::signed_in(), |r: &Request| {
            let path = r.url.replace(BASE, "");
            if path == "/integrations/drive" && r.method == "DELETE" {
                Some(reply(204, json!(null)))
            } else {
                Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } })))
            }
        });
        let disconnected = shapes::ReplyShapes::from_value(&run_source(&mut disconnect, "driveDisconnect", &[])).unwrap();
        assert!(disconnected.ok);
        assert_eq!(disconnect.paths(), ["DELETE /integrations/drive"]);
    }

    #[test]
    fn import_consent_errors_use_the_agreement_texts() {
        let current = failure_from(
            403,
            Some(&json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "message": "agree", "details": { "service": "drive", "version": "1.0" } } })),
            "",
        );
        let row = shapes::ReplyShapes::from_value(&import_value("ko", Err(current))).unwrap();
        assert!(!row.ok);
        assert_eq!(row.error, catalog_text("ko", CONNECTION_CONSENT_NEEDED_TEXT, &[]));
        let next = failure_from(
            403,
            Some(&json!({ "error": { "code": "CONNECTION_CONSENT_REQUIRED", "message": "agree", "details": { "service": "drive", "version": "2.0" } } })),
            "",
        );
        let row = shapes::ReplyShapes::from_value(&import_value("en", Err(next))).unwrap();
        assert!(!row.ok);
        assert_eq!(row.error, catalog_text("en", CONNECTION_CONSENT_TEXT, &[]));
    }

    #[test]
    fn a_missing_file_is_already_removed() {
        let failure = failure_from(404, Some(&json!({ "error": { "code": "NOT_FOUND" } })), "");
        let removed = shapes::ReplyShapes::from_value(&remove_value("ko", Err(failure))).unwrap();
        assert!(removed.ok);
        assert_eq!(removed.error, "");
    }

    #[test]
    fn remove_and_disconnect_failures_use_their_texts() {
        let failure = failure_from(500, Some(&json!({ "error": { "code": "INTERNAL" } })), "");
        let removed = shapes::ReplyShapes::from_value(&remove_value("ko", Err(failure.clone()))).unwrap();
        assert!(!removed.ok);
        assert_eq!(removed.error, catalog_text("ko", REMOVE_FAILED, &[]));
        let disconnected = shapes::ReplyShapes::from_value(&disconnect_value("en", Err(failure))).unwrap();
        assert!(!disconnected.ok);
        assert_eq!(disconnected.error, catalog_text("en", DISCONNECT_FAILED, &[]));
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Start,
    Connecting(String),
    Authorizing { verifier: String, state: String },
    Exchanging,
    Done,
}

#[derive(Debug)]
pub struct DriveConnect {
    step: Step,
}

impl DriveConnect {
    pub fn new() -> DriveConnect {
        DriveConnect { step: Step::Start }
    }
}

impl Flow for DriveConnect {
    fn step(&mut self, app: &mut App, store: &mut Store, _now: f64, got: Got) -> Next {
        match std::mem::replace(&mut self.step, Step::Done) {
            Step::Start => {
                let mut bytes = [0u8; 32];
                if random_bytes(store, &mut bytes).is_err() {
                    return done(app, false, CONNECT_FAILED);
                }
                let verifier = base64url(&bytes);
                self.step = Step::Connecting(verifier.clone());
                post_drive_connect(&pkce_challenge(&verifier))
            }
            Step::Connecting(verifier) => match data_of(got) {
                Ok(Some(body)) => {
                    let url = text(&body, "authorizationUrl");
                    let state = text(&body, "state");
                    if url.is_empty() || state.is_empty() {
                        return done(app, false, CONNECT_FAILED);
                    }
                    self.step = Step::Authorizing {
                        verifier,
                        state: state.clone(),
                    };
                    Next::Need(Need::Native(open_auth_session(&url, CALLBACK, &state, false)))
                }
                Ok(None) => done(app, false, CONNECT_FAILED),
                Err(failure) => connect_failed(app, &failure),
            },
            Step::Authorizing { verifier, state } => match got {
                Got::Native(outcome) => match auth_reply(&outcome) {
                    Ok(callback) => {
                        if query_param(&callback, "state").as_deref() != Some(state.as_str()) {
                            return done(app, false, CONNECT_FAILED);
                        }
                        if query_param(&callback, "status").as_deref() == Some("error") {
                            let reason = query_param(&callback, "reason").unwrap_or_default();
                            return done(app, false, reason_key(&reason));
                        }
                        let Some(code) = query_param(&callback, "code") else {
                            return done(app, false, CONNECT_FAILED);
                        };
                        self.step = Step::Exchanging;
                        post_drive_exchange(&code, &verifier)
                    }
                    Err((499, _)) => answer(false, String::new()),
                    Err(_) => done(app, false, CONNECT_FAILED),
                },
                _ => done(app, false, CONNECT_FAILED),
            },
            Step::Exchanging => match data_of(got) {
                Ok(_) => done(app, true, ""),
                Err(failure) => connect_failed(app, &failure),
            },
            Step::Done => done(app, false, CONNECT_FAILED),
        }
    }
}
