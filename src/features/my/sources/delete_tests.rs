use exact_runner::{Outcome, Request, Response};
use serde_json::{json, Value as Json};

use super::account::{Delete, DeleteAccount};
use crate::app::flow::Reply;
use crate::app::world::{signed_in, World, BASE};
use crate::features::auth::AccountDeleted;
use crate::shapes::{self, ContractValue};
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
