use exact_runner::{Outcome, Request, Response};
use serde_json::{json, Value as Json};

use super::account::{Delete, DeleteAccount};
use super::delete_with::DeleteWith;
use crate::app::flow::Reply;
use crate::app::world::{signed_in, World, BASE};
use crate::features::auth::{AccountDeleted, Provider};
use crate::shapes::{self, ContractValue};
use crate::shared::infra::secret::Sessions;
use crate::shared::testing::reply;

fn native(body: Json) -> Outcome {
    Outcome::Response(Response {
        status: 200,
        headers: vec![],
        body: body.to_string().into_bytes(),
    })
}

fn session() -> Outcome {
    reply(
        200,
        json!({ "data": { "accessToken": "a", "refreshToken": "r", "expiresIn": 900, "user": { "id": "u" } } }),
    )
}

fn world(provider: &'static str) -> World {
    World::new(&signed_in(), move |r: &Request| {
        let path = r.url.replace(BASE, "");
        Some(match (r.method.as_str(), path.as_str()) {
            ("GET", "/me/contact") => reply(200, json!({ "data": { "phone": "01012345678" } })),
            ("POST", "/auth/phone/verify") => session(),
            ("GET", "/auth/me") => reply(200, json!({ "data": { "provider": provider } })),
            ("DELETE", "/me") => reply(204, Json::Null),
            _ => reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } })),
        })
    })
}

fn run_delete(w: &mut World) -> (bool, String) {
    let reply = w.run(DeleteAccount {
        code: "123456".into(),
        step: Delete::Contact,
        forget: AccountDeleted::default(),
        apple: false,
    });
    match reply {
        Reply::Answer(Ok(value)) => {
            let reply = shapes::ReplyShapes::from_value(&value).expect("a delete reply");
            (reply.ok, reply.error)
        }
        other => panic!("expected a delete answer, got {other:?}"),
    }
}

#[test]
fn a_non_apple_account_deletes_without_an_apple_code() {
    let mut w = world("phone");
    let (ok, error) = run_delete(&mut w);
    assert!(ok, "{error}");
    let delete = w.calls.iter().find(|c| c.method == "DELETE" && c.path == "/me").expect("a delete call");
    assert_eq!(delete.body, Json::Null);
    assert!(w.paths().contains(&"GET /auth/me".to_string()));
}

#[test]
fn an_apple_account_sends_the_reauthorization_code_in_the_delete_body() {
    let mut w = world("apple");
    w.native = Box::new(|request: &Request| {
        let call: Json = serde_json::from_slice(&request.body).unwrap_or_default();
        if call["extension"] == "passkeys" && call["send"] == "get" {
            let token = json!({ "authorization": { "id_token": "apple-jwt", "code": "apple-code" } }).to_string();
            Some(native(json!({
                "type": "identity",
                "id": "",
                "configURL": "https://appleid.apple.com",
                "isAutoSelected": false,
                "token": token,
                "handle": "h"
            })))
        } else {
            Some(native(json!({ "error": "NotSupportedError" })))
        }
    });
    let (ok, error) = run_delete(&mut w);
    assert!(ok, "{error}");
    let delete = w.calls.iter().find(|c| c.method == "DELETE" && c.path == "/me").expect("a delete call");
    assert_eq!(delete.body, json!({ "appleAuthorizationCode": "apple-code" }));
}

#[test]
fn cancelling_the_apple_check_stops_the_delete_and_says_why() {
    let mut w = world("apple");
    w.native = Box::new(|request: &Request| {
        let call: Json = serde_json::from_slice(&request.body).unwrap_or_default();
        assert_eq!((call["extension"].as_str(), call["send"].as_str()), (Some("passkeys"), Some("get")));
        Some(native(json!({ "error": "NetworkError", "apple": { "code": "canceled" } })))
    });
    let (ok, error) = run_delete(&mut w);
    assert!(!ok);
    assert_eq!(error, "Apple 확인을 마쳐야 탈퇴할 수 있어요");
    assert!(!w.paths().iter().any(|path| path == "DELETE /me"));
}

#[test]
fn a_failed_apple_check_before_the_delete_is_kept_for_support() {
    let mut w = world("apple");
    w.native = Box::new(|_| Some(native(json!({ "error": "IdentityCredentialError", "apple": { "code": "failed" } }))));
    w.run(crate::app::diagnostics::SignInLog::new(DeleteAccount {
        code: "123456".into(),
        step: Delete::Contact,
        forget: AccountDeleted::default(),
        apple: false,
    }));
    let kept = String::from_utf8_lossy(&w.stored[crate::app::diagnostics::SIGN_IN_FILE]).into_owned();
    assert!(
        kept.contains(r#""apple":"failed""#) && kept.contains(r#""code":"IdentityCredentialError""#),
        "{kept}"
    );
}

fn callback(status: u16, body: &str) -> Outcome {
    Outcome::Response(Response {
        status,
        headers: vec![],
        body: body.as_bytes().to_vec(),
    })
}

fn signed(id: &str) -> Outcome {
    reply(
        200,
        json!({ "data": { "accessToken": "n", "refreshToken": "nr", "expiresIn": 900, "user": { "id": id } } }),
    )
}

fn run_with(w: &mut World, provider: Provider) -> (bool, String) {
    let reply = w.run(DeleteWith::new(provider));
    match reply {
        Reply::Answer(Ok(value)) => {
            let reply = shapes::ReplyShapes::from_value(&value).expect("a delete reply");
            (reply.ok, reply.error)
        }
        other => panic!("expected a delete answer, got {other:?}"),
    }
}

fn with_world(provider: &'static str, me_id: &'static str, signed_id: &'static str, auth: Outcome) -> World {
    World::new(&signed_in(), move |r: &Request| {
        let path = r.url.replace(BASE, "");
        Some(if r.is_auth() {
            auth.clone()
        } else if path.contains("/start") {
            reply(
                200,
                json!({ "data": { "authorizationUrl": "https://accounts.google.com/o/oauth2/v2/auth?client_id=g&state=s1", "state": "s1" } }),
            )
        } else {
            match (r.method.as_str(), path.as_str()) {
                ("GET", "/auth/me") => reply(200, json!({ "data": { "id": me_id, "provider": provider } })),
                ("POST", "/auth/apple/native") => signed(signed_id),
                ("POST", "/auth/exchange") => signed(signed_id),
                ("DELETE", "/me") => reply(204, Json::Null),
                _ => reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } })),
            }
        })
    })
}

fn apple_pass(w: &mut World, body: Json) {
    w.native = Box::new(move |request: &Request| {
        let call: Json = serde_json::from_slice(&request.body).unwrap_or_default();
        Some(if call["extension"] == "passkeys" && call["send"] == "get" {
            native(body.clone())
        } else {
            native(json!({ "error": "NotSupportedError" }))
        })
    });
}

fn stored_token(w: &World) -> Option<String> {
    Sessions::read(&w.store).unwrap().map(|session| session.access_token)
}

#[test]
fn the_same_google_account_deletes_and_forgets_the_session() {
    let mut w = with_world("google", "u", "u", callback(200, "push://auth/callback?code=c1&state=s1"));
    let (ok, error) = run_with(&mut w, Provider::Google);
    assert!(ok, "{error}");
    let delete = w.calls.iter().find(|c| c.method == "DELETE" && c.path == "/me").expect("a delete call");
    assert_eq!(delete.body, Json::Null);
    assert_eq!(stored_token(&w), None);
}

#[test]
fn the_same_apple_account_deletes_with_its_code_and_forgets_the_session() {
    let mut w = with_world("apple", "u", "u", callback(499, "cancelled"));
    let token = json!({ "authorization": { "id_token": "apple-jwt", "code": "apple-code" } }).to_string();
    apple_pass(
        &mut w,
        json!({
            "type": "identity",
            "id": "",
            "configURL": "https://appleid.apple.com",
            "isAutoSelected": false,
            "token": token,
            "handle": "h"
        }),
    );
    let (ok, error) = run_with(&mut w, Provider::Apple);
    assert!(ok, "{error}");
    let delete = w.calls.iter().find(|c| c.method == "DELETE" && c.path == "/me").expect("a delete call");
    assert_eq!(delete.body, json!({ "appleAuthorizationCode": "apple-code" }));
    assert_eq!(stored_token(&w), None);
}

#[test]
fn another_google_account_sends_no_delete_and_keeps_the_session() {
    let mut w = with_world("google", "u", "other", callback(200, "push://auth/callback?code=c1&state=s1"));
    let (ok, error) = run_with(&mut w, Provider::Google);
    assert!(!ok);
    assert_eq!(error, "다른 계정으로 로그인했어요. 지금 쓰는 계정으로 다시 로그인해 주세요.");
    assert!(!w.paths().iter().any(|path| path == "DELETE /me"));
    assert_eq!(stored_token(&w).as_deref(), Some("a"));
}

#[test]
fn a_cancelled_google_sign_in_sends_no_delete() {
    let mut w = with_world("google", "u", "u", callback(499, "cancelled"));
    let (ok, error) = run_with(&mut w, Provider::Google);
    assert!(!ok);
    assert_eq!(error, "Google 확인을 마쳐야 탈퇴할 수 있어요");
    assert!(!w.paths().iter().any(|path| path == "DELETE /me"));
    assert_eq!(stored_token(&w).as_deref(), Some("a"));
}

#[test]
fn a_cancelled_apple_sign_in_sends_no_delete() {
    let mut w = with_world("apple", "u", "u", callback(499, "cancelled"));
    apple_pass(&mut w, json!({ "error": "NetworkError", "apple": { "code": "canceled" } }));
    let (ok, error) = run_with(&mut w, Provider::Apple);
    assert!(!ok);
    assert_eq!(error, "Apple 확인을 마쳐야 탈퇴할 수 있어요");
    assert!(!w.paths().iter().any(|path| path == "DELETE /me"));
    assert_eq!(stored_token(&w).as_deref(), Some("a"));
}
