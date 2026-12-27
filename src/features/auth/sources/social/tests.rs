use exact_runner::{Outcome, Request, Response};
use serde_json::{json, Value};

use super::*;
use crate::app::diagnostics::{SignInLog, SIGN_IN_FILE};
use crate::app::runtime::Start;
use crate::app::world::{World, BASE};
use crate::features::auth::VerifyCode;
use crate::shared::infra::secret::Sessions;
use crate::shared::testing::reply;

const AUTHORIZE: &str = "https://accounts.google.com/o/oauth2/v2/auth?client_id=g&state=s1";

fn session() -> Outcome {
    reply(
        200,
        json!({ "data": { "accessToken": "a", "refreshToken": "r", "expiresIn": 900, "user": { "id": "u" } } }),
    )
}

fn native(body: Value) -> Outcome {
    Outcome::Response(Response {
        status: 200,
        headers: vec![],
        body: body.to_string().into_bytes(),
    })
}

fn callback(status: u16, body: &str) -> Outcome {
    Outcome::Response(Response {
        status,
        headers: vec![],
        body: body.as_bytes().to_vec(),
    })
}

fn answer(reply: Reply) -> (bool, String) {
    let Reply::Answer(Ok(value)) = reply else {
        panic!("expected an answer, got {reply:?}")
    };
    let parsed = crate::shared::testing::shape_json("SignInReply", &value);
    (
        parsed["ok"].as_bool().unwrap_or_default(),
        parsed["message"].as_str().unwrap_or_default().to_string(),
    )
}

fn query(url: &str, name: &str) -> String {
    url::Url::parse(&format!("{BASE}/{url}"))
        .unwrap()
        .query_pairs()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.into_owned())
        .unwrap_or_default()
}

fn oauth_world(auth: Outcome, exchange: Outcome) -> World {
    World::new(&[], move |r: &Request| {
        let path = r.url.replace(BASE, "");
        Some(if path.contains("/start") {
            reply(200, json!({ "data": { "authorizationUrl": AUTHORIZE, "state": "s1", "expiresAt": "x" } }))
        } else if r.is_auth() {
            auth.clone()
        } else if path == "/auth/exchange" {
            exchange.clone()
        } else {
            reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } }))
        })
    })
}

#[test]
fn google_starts_pkce_opens_the_auth_session_on_push_callback_and_exchanges_the_code() {
    let mut world = oauth_world(callback(200, "push://auth/callback?code=c1&state=s1"), session());
    assert_eq!(answer(world.run(OAuthSignIn::new(Provider::Google))), (true, String::new()));
    let start = world.calls[0].path.trim_start_matches('/').to_string();
    assert!(start.starts_with("auth/google/start?"), "{start}");
    assert_eq!(query(&start, "codeChallengeMethod"), "S256");
    assert_eq!(query(&start, "redirectUri"), "push://auth/callback");
    let auth: Value = world.calls[1].body.clone();
    assert_eq!(
        (
            world.calls[1].path.as_str(),
            auth["url"].as_str(),
            auth["callback"].as_str(),
            auth["state"].as_str()
        ),
        ("exact-auth:", Some(AUTHORIZE), Some(AUTH_CALLBACK), Some("s1"))
    );
    let exchange = &world.calls[2];
    assert_eq!(exchange.path, "/auth/exchange");
    assert_eq!(exchange.body["code"], "c1");
    let verifier = exchange.body["codeVerifier"].as_str().unwrap();
    assert_eq!(pkce_challenge(verifier), query(&start, "codeChallenge"));
    assert_eq!(Sessions::read(&world.store).unwrap().map(|s| s.access_token), Some("a".into()));
}

#[test]
fn a_created_social_account_asks_for_the_private_profile_and_an_existing_one_does_not() {
    let created = reply(
        200,
        json!({ "data": { "accessToken": "a", "refreshToken": "r", "expiresIn": 900, "created": true } }),
    );
    let mut newly = oauth_world(callback(200, "push://auth/callback?code=c1&state=s1"), created);
    assert_eq!(answer(newly.run(OAuthSignIn::new(Provider::Google))), (true, String::new()));
    assert!(newly.app.auth.profile_default_pending);
    let mut existing = oauth_world(callback(200, "push://auth/callback?code=c1&state=s1"), session());
    assert_eq!(answer(existing.run(OAuthSignIn::new(Provider::Google))), (true, String::new()));
    assert!(!existing.app.auth.profile_default_pending);
}

#[test]
fn a_sign_in_that_cancels_a_deletion_is_told_once_and_not_after_sign_out() {
    let restored = reply(
        200,
        json!({ "data": { "accessToken": "a", "refreshToken": "r", "expiresIn": 900, "restored": true } }),
    );
    let told = |answered: exact_runner::Outcome, provider: Option<Provider>| {
        let mut world = oauth_world(callback(200, "push://auth/callback?code=c1&state=s1"), answered);
        match provider {
            Some(provider) => world.run(OAuthSignIn::new(provider)),
            None => world.run(AppleSignIn::default()),
        };
        world
    };
    for provider in [Provider::Google, Provider::Github] {
        let world = told(restored.clone(), Some(provider));
        assert_eq!(world.app.auth.restored, Some(world.app.auth.sessions.sign_in()));
    }
    let mut world = told(restored.clone(), Some(Provider::Google));
    world.app.auth.sessions.clear(&mut world.store).unwrap();
    assert_ne!(world.app.auth.restored, Some(world.app.auth.sessions.sign_in()));
    let world = told(session(), Some(Provider::Google));
    assert_eq!(world.app.auth.restored, None);
}

#[test]
fn an_apple_sign_in_that_cancels_a_deletion_is_told_too() {
    let token = json!({ "authorization": { "id_token": "apple-jwt" } });
    let mut world = World::new(&[], |r: &Request| {
        Some(if r.url.ends_with("/auth/apple/native") {
            reply(
                200,
                json!({ "data": { "accessToken": "a", "refreshToken": "r", "expiresIn": 900, "restored": true } }),
            )
        } else {
            reply(404, json!({}))
        })
    });
    world.native = Box::new(move |_: &Request| {
        Some(native(
            json!({ "type": "identity", "id": "", "configURL": APPLE_CONFIG_URL, "isAutoSelected": false, "token": token, "handle": "h" }),
        ))
    });
    assert_eq!(answer(world.run(AppleSignIn::default())), (true, String::new()));
    assert_eq!(world.app.auth.restored, Some(world.app.auth.sessions.sign_in()));
}

#[test]
fn a_dismissed_auth_session_is_quiet_and_signs_nobody_in() {
    let mut world = oauth_world(callback(499, "cancelled"), session());
    assert_eq!(answer(world.run(OAuthSignIn::new(Provider::Google))), (false, String::new()));
    assert_eq!(world.paths().len(), 2);
    assert_eq!(Sessions::read(&world.store).unwrap(), None);
}

#[test]
fn an_error_callback_or_a_refused_exchange_says_the_providers_sign_in_failed() {
    let mut refused = oauth_world(
        callback(200, "push://auth/callback?code=c1&state=s1"),
        reply(401, json!({ "error": { "code": "UNAUTHENTICATED", "message": "invalid code" } })),
    );
    assert_eq!(
        answer(refused.run(OAuthSignIn::new(Provider::Google))),
        (false, "Google 로그인에 실패했어요".into())
    );
    let mut blocked = oauth_world(callback(200, "push://auth/callback?error=EMPLOYER_WORKSPACE_REQUIRED&state=s1"), session());
    assert_eq!(
        answer(blocked.run(OAuthSignIn::new(Provider::Google))),
        (false, "Google 로그인에 실패했어요".into())
    );
    assert_eq!(Sessions::read(&blocked.store).unwrap(), None);
}

fn asks_passkeys(request: &Request) -> bool {
    let call: Value = serde_json::from_slice(&request.body).unwrap_or_default();
    call["extension"] == "passkeys" && call["send"] == "get"
}

fn apple_world(credential: Value) -> World {
    let mut world = World::new(&[], |r: &Request| {
        Some(if r.url.ends_with("/auth/apple/native") {
            session()
        } else {
            reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } }))
        })
    });
    world.native = Box::new(move |r: &Request| {
        Some(native(if asks_passkeys(r) {
            credential.clone()
        } else {
            json!({ "error": "NotSupportedError" })
        }))
    });
    world
}

fn sent_nonce(world: &World) -> String {
    world
        .calls
        .iter()
        .find(|c| c.path == "/auth/apple/native")
        .map(|c| c.body["nonce"].as_str().unwrap_or_default().to_string())
        .unwrap_or_default()
}

#[test]
fn apple_asks_the_system_sheet_with_the_hashed_nonce_and_posts_the_token_with_the_raw_one() {
    let token =
        json!({ "authorization": { "id_token": "apple-jwt", "code": "c", "state": "" }, "user": { "name": { "firstName": "영준", "lastName": "채" } } });
    let asked = std::rc::Rc::new(std::cell::RefCell::new(Value::Null));
    let seen = asked.clone();
    let mut world = World::new(&[], |r: &Request| {
        Some(if r.url.ends_with("/auth/apple/native") {
            session()
        } else {
            reply(404, json!({}))
        })
    });
    world.native = Box::new(move |r: &Request| {
        *seen.borrow_mut() = serde_json::from_slice(&r.body).unwrap_or_default();
        assert!(asks_passkeys(r));
        Some(native(
            json!({ "type": "identity", "id": "", "configURL": APPLE_CONFIG_URL, "isAutoSelected": false, "token": token, "handle": "h" }),
        ))
    });
    assert_eq!(answer(world.run(AppleSignIn::default())), (true, String::new()));
    let asked = asked.borrow();
    let provider = &asked["args"]["identity"]["providers"][0];
    assert_eq!(
        (asked["send"].as_str(), provider["configURL"].as_str(), provider["clientId"].as_str()),
        (Some("get"), Some(APPLE_CONFIG_URL), Some(APPLE_CLIENT_ID))
    );
    let posted = world.calls.iter().find(|c| c.path == "/auth/apple/native").unwrap();
    assert_eq!(posted.body["identityToken"], "apple-jwt");
    assert_eq!(posted.body["fullName"], json!({ "givenName": "영준", "familyName": "채" }));
    assert_eq!(
        provider["params"]["nonce"].as_str().unwrap(),
        sha256_hex(posted.body["nonce"].as_str().unwrap())
    );
}

#[test]
fn a_repeated_apple_sign_in_has_no_name_and_still_signs_in() {
    let token = json!({ "authorization": { "id_token": "apple-jwt" } });
    let mut world = apple_world(json!({ "type": "identity", "id": "", "configURL": APPLE_CONFIG_URL, "isAutoSelected": false, "token": token, "handle": "h" }));
    assert_eq!(answer(world.run(AppleSignIn::default())), (true, String::new()));
    let posted = world.calls.iter().find(|c| c.path == "/auth/apple/native").unwrap();
    assert_eq!(posted.body["fullName"], json!({ "givenName": null, "familyName": null }));
}

#[test]
fn a_token_the_host_sends_as_text_is_read_as_its_json() {
    let token = json!({ "authorization": { "id_token": "apple-jwt" } }).to_string();
    let mut world = apple_world(json!({ "type": "identity", "id": "", "configURL": APPLE_CONFIG_URL, "isAutoSelected": false, "token": token, "handle": "h" }));
    assert_eq!(answer(world.run(AppleSignIn::default())), (true, String::new()));
    assert!(!sent_nonce(&world).is_empty());
}

#[test]
fn a_dismissed_apple_sheet_is_quiet_and_an_apple_failure_says_so() {
    let mut dismissed = apple_world(json!({ "error": "NetworkError", "apple": { "code": "canceled" } }));
    assert_eq!(answer(dismissed.run(AppleSignIn::default())), (false, String::new()));
    let mut failed = apple_world(json!({ "error": "IdentityCredentialError" }));
    assert_eq!(answer(failed.run(AppleSignIn::default())), (false, "Apple 로그인에 실패했어요".into()));
    assert!(failed.calls.is_empty());
}

#[test]
fn an_apple_sign_in_the_server_refuses_says_so_and_stores_no_session() {
    let token = json!({ "authorization": { "id_token": "apple-jwt" } });
    let mut world = World::new(&[], |_: &Request| {
        Some(reply(401, json!({ "error": { "code": "UNAUTHENTICATED", "message": "invalid token" } })))
    });
    world.native = Box::new(move |r: &Request| {
        assert!(asks_passkeys(r));
        Some(native(
            json!({ "type": "identity", "id": "", "configURL": APPLE_CONFIG_URL, "isAutoSelected": false, "token": token, "handle": "h" }),
        ))
    });
    assert_eq!(answer(world.run(AppleSignIn::default())), (false, "Apple 로그인에 실패했어요".into()));
    assert!(!sent_nonce(&world).is_empty());
    assert_eq!(Sessions::read(&world.store).unwrap(), None);
}

#[test]
fn the_body_of_the_exchange_is_the_code_and_verifier_only() {
    let mut world = oauth_world(callback(200, "push://auth/callback?code=c1&state=s1"), session());
    world.run(OAuthSignIn::new(Provider::Google));
    let keys: Vec<String> = world.calls[2].body.as_object().unwrap().keys().cloned().collect();
    assert_eq!(keys, ["code", "codeVerifier", "profilePublic"]);
    assert_eq!(world.calls[2].body["profilePublic"], json!(false));
}

const SECRETS: [&str; 6] = ["SECRET-TOKEN", "SECRET-NONCE", "SECRET-CODE", "SECRET-MESSAGE", "SECRET-NAME", "SECRET-MAIL"];

fn failing_apple(answer_body: Value) -> World {
    apple_world(answer_body)
}

fn try_apple(world: &mut World) -> (bool, String) {
    answer(world.run(SignInLog::new(AppleSignIn::default())))
}

fn sign_in_file(world: &World) -> String {
    world
        .stored
        .get(SIGN_IN_FILE)
        .map(|bytes| String::from_utf8_lossy(bytes).into_owned())
        .unwrap_or_default()
}

fn support_text(world: &mut World) -> String {
    let Some(Ok(Start::Flow(flow))) = crate::features::my::start(&mut world.app, &mut world.store, "meSettings", &[]) else {
        panic!("meSettings is a flow")
    };
    let id = world.spawn_boxed(flow);
    world.settle();
    match world.done.remove(&id).expect("finished") {
        Reply::Answer(Ok(value)) => shapes::MySettings::from_value(&value).expect("settings").support_body,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_failed_apple_sign_in_is_still_in_the_support_text_after_a_restart_and_a_phone_sign_in() {
    let mut failed = failing_apple(json!({ "error": "IdentityCredentialError", "apple": { "code": "unknown" } }));
    assert!(!try_apple(&mut failed).0);
    let mut later = World::new(&[], |r: &Request| {
        Some(if r.url.ends_with("/auth/phone/verify") {
            session()
        } else {
            reply(200, json!({ "data": {} }))
        })
    });
    later.stored = failed.stored.clone();
    later.run(VerifyCode {
        phone: "+821000000000".into(),
        code: "000000".into(),
    });
    assert!(Sessions::load(&later.store).is_some());
    let text = support_text(&mut later);
    assert!(text.contains("signin apple step=reply code=IdentityCredentialError apple=unknown"), "{text}");
    assert!(!crate::app::diagnostics::startup_diagnostics(&serde_json::from_str(&sign_in_file(&later)).unwrap()).contains("signin"));
}

#[test]
fn nothing_but_fixed_words_reaches_the_file_or_the_support_text() {
    let mut module = failing_apple(json!({ "error": "SECRET-CODE", "message": "SECRET-MESSAGE", "apple": { "code": "SECRET-TOKEN" } }));
    try_apple(&mut module);
    let mut token = failing_apple(
        json!({ "type": "identity", "id": "SECRET-MAIL", "configURL": APPLE_CONFIG_URL, "isAutoSelected": false,
        "token": { "authorization": { "code": "SECRET-CODE" }, "user": { "name": { "firstName": "SECRET-NAME" } } }, "handle": "SECRET-NONCE" }),
    );
    token.stored = module.stored.clone();
    try_apple(&mut token);
    let mut server = World::new(&[], |_: &Request| {
        Some(reply(401, json!({ "error": { "code": "secret-code", "message": "SECRET-MESSAGE" } })))
    });
    server.native = Box::new(|_: &Request| {
        Some(native(
            json!({ "type": "identity", "id": "", "configURL": APPLE_CONFIG_URL, "isAutoSelected": false, "token": { "authorization": { "id_token": "SECRET-TOKEN" } }, "handle": "h" }),
        ))
    });
    server.stored = token.stored.clone();
    try_apple(&mut server);
    let file = sign_in_file(&server);
    let mut reader = World::new(&[], |_: &Request| Some(reply(200, json!({ "data": {} }))));
    reader.stored = server.stored.clone();
    for line in ["step=reply code=other apple=other", "step=token code=other", "step=server code=HTTP_401"] {
        assert!(support_text(&mut reader).contains(line), "{line}: {file}");
    }
    let text = support_text(&mut reader);
    for secret in SECRETS {
        assert!(!file.contains(secret) && !text.contains(secret), "{secret}: {file} {text}");
    }
}

#[test]
fn only_a_real_cancel_is_quiet_and_only_five_lines_stay_past_a_successful_sign_in() {
    for quiet in [
        json!({ "error": "NetworkError", "apple": { "code": "canceled" } }),
        json!({ "error": "AbortError" }),
    ] {
        let mut world = failing_apple(quiet);
        assert_eq!(try_apple(&mut world), (false, String::new()));
        assert!(sign_in_file(&world).is_empty());
    }
    let mut world = failing_apple(json!({ "error": "NotAllowedError", "apple": { "code": "notInteractive" } }));
    assert_eq!(try_apple(&mut world), (false, "Apple 로그인에 실패했어요".into()));
    for _ in 0..6 {
        try_apple(&mut world);
    }
    assert_eq!(sign_in_file(&world).matches("notInteractive").count(), 5);
    let mut ok = failing_apple(
        json!({ "type": "identity", "id": "", "configURL": APPLE_CONFIG_URL, "isAutoSelected": false, "token": { "authorization": { "id_token": "apple-jwt" } }, "handle": "h" }),
    );
    ok.stored = world.stored.clone();
    assert!(try_apple(&mut ok).0);
    assert_eq!(sign_in_file(&ok).matches("notInteractive").count(), 5);
    ok.run(crate::features::auth::SignOut::default());
    assert!(sign_in_file(&ok).is_empty(), "{}", sign_in_file(&ok));
}
