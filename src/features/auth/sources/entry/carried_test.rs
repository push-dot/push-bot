use exact_runner::Response;

use super::*;
use crate::features::auth::{AppleSignIn, LinkCountry, OAuthSignIn, Provider, APPLE_CONFIG_URL};

fn verify_body(extra: Value) -> Outcome {
    let mut data = json!({ "accessToken": "A", "refreshToken": "R", "expiresIn": 900 });
    if let Value::Object(fields) = extra {
        for (key, value) in fields {
            data[key] = value;
        }
    }
    reply(200, json!({ "data": data }))
}

fn carried_fields(status: &str, phone_verified: bool, terms_valid: bool) -> Value {
    json!({
        "created": false,
        "terms": { "version": "1.4", "termsValid": terms_valid, "age14At": "a", "serviceTermsAt": "b", "privacyAt": "c" },
        "botAccess": { "status": status, "source": null, "invitesLeft": 0, "phoneVerified": phone_verified, "joinedAt": null, "admittedAt": null }
    })
}

#[test]
fn a_carried_sign_in_answer_is_the_next_screen_and_an_absent_one_is_read_as_today() {
    let run = |extra: Value, routes: Vec<(&'static str, Outcome)>| {
        let mut world = World::new(
            &[],
            router(std::iter::once(("POST /auth/phone/verify", verify_body(extra))).chain(routes).collect()),
        );
        world.run(VerifyCode {
            phone: "p".into(),
            code: "c".into(),
        });
        let screen = read_access(&mut world);
        (world.paths(), screen)
    };
    let (paths, screen) = run(carried_fields("ADMITTED", true, true), vec![]);
    assert_eq!(paths, ["POST /auth/phone/verify"]);
    assert_eq!(screen.unwrap().kind, crate::features::auth::AccessKind::Admitted);
    let (paths, screen) = run(carried_fields("NONE", true, false), vec![]);
    assert_eq!(paths, ["POST /auth/phone/verify"]);
    assert_eq!(screen.unwrap().step, Step::Terms);
    let (paths, screen) = run(carried_fields("NONE", false, false), vec![]);
    assert_eq!(paths, ["POST /auth/phone/verify"]);
    assert_eq!(screen.unwrap().step, Step::Contact);
    let carried_new =
        json!({ "created": true, "terms": { "version": "1.4", "termsValid": true }, "botAccess": { "status": "ADMITTED", "phoneVerified": true } });
    let mut created = World::new(&[], router(vec![("POST /auth/phone/verify", verify_body(carried_new))]));
    created.run(VerifyCode {
        phone: "p".into(),
        code: "c".into(),
    });
    let screen = read_access(&mut created);
    assert_eq!(created.paths(), ["POST /auth/phone/verify"]);
    assert_eq!(created.calls[0].body, json!({ "phone": "p", "code": "c", "profilePublic": false }));
    assert_eq!(screen.unwrap().kind, crate::features::auth::AccessKind::Admitted);
    let (paths, screen) = run(json!({ "created": false, "terms": null, "botAccess": null }), vec![]);
    assert_eq!(paths, ["POST /auth/phone/verify"]);
    assert_ne!(screen.unwrap().kind, crate::features::auth::AccessKind::Admitted);
    let banned = json!({ "created": false, "terms": { "version": "1.4", "termsValid": true }, "botAccess": { "status": "BANNED", "phoneVerified": true } });
    let (paths, screen) = run(
        banned,
        vec![("GET /me/consents", consent(terms())), ("GET /me/bot-access", access("WAITLISTED"))],
    );
    assert_eq!(paths, ["POST /auth/phone/verify", "GET /me/consents", "GET /me/bot-access"]);
    assert_eq!(screen.unwrap().kind, crate::features::auth::AccessKind::Waiting);
    let (paths, _) = run(
        json!({ "created": true }),
        vec![
            ("PATCH /me/settings", reply(200, json!({ "data": { "profilePublic": false } }))),
            ("GET /me/consents", consent(terms())),
            ("GET /me/bot-access", access("ADMITTED")),
        ],
    );
    assert_eq!(
        paths,
        ["POST /auth/phone/verify", "PATCH /me/settings", "GET /me/consents", "GET /me/bot-access"]
    );
}

fn terms_answer(extra: Value) -> Outcome {
    let mut data = json!({
        "terms": { "version": "1.4", "termsValid": true, "age14At": "a", "serviceTermsAt": "b", "privacyAt": "c" }
    });
    if let Value::Object(fields) = extra {
        for (key, value) in fields {
            data[key] = value;
        }
    }
    reply(200, json!({ "data": data }))
}

fn agree(world: &mut World) {
    let agreed = world.run(AgreeTerms {
        marketing: true,
        version: "1.4".into(),
        retried: false,
        country: String::new(),
    });
    assert!(matches!(agreed, Reply::Agreed { ok: true, .. }));
}

#[test]
fn a_terms_answer_joins_or_keeps_the_consent_and_an_invite_redeems_next() {
    let admitted = json!({ "botAccess": { "status": "ADMITTED", "phoneVerified": true } });
    let mut joined = World::new(&signed_in(), router(vec![("PUT /me/consents/terms", terms_answer(admitted))]));
    agree(&mut joined);
    assert_eq!(joined.calls[0].body["joinBot"], json!(true));
    let screen = read_access(&mut joined);
    assert_eq!(joined.paths(), ["PUT /me/consents/terms"]);
    assert_eq!(screen.unwrap().kind, crate::features::auth::AccessKind::Admitted);

    let mut invited = World::new(
        &with(&[("invite", "INV1")]),
        router(vec![
            ("PUT /me/consents/terms", consent(terms())),
            ("GET /me/consents", consent(terms())),
            ("GET /me/bot-access", access("NONE")),
            ("POST /me/bot-access/redeem", redeem_ok()),
        ]),
    );
    agree(&mut invited);
    assert!(invited.calls[0].body.get("joinBot").is_none());
    let screen = read_access(&mut invited);
    assert_eq!(
        invited.paths(),
        ["PUT /me/consents/terms", "GET /me/consents", "GET /me/bot-access", "POST /me/bot-access/redeem"]
    );
    assert_eq!(
        invited.calls.iter().find(|call| call.path == "/me/bot-access/redeem").unwrap().body,
        json!({ "code": "INV1" })
    );
    assert_eq!(screen.unwrap().kind, crate::features::auth::AccessKind::Admitted);

    let mut phone = World::new(
        &signed_in(),
        router(vec![(
            "PUT /me/consents/terms",
            terms_answer(json!({ "botAccess": null, "botAccessError": { "code": "PHONE_REQUIRED" } })),
        )]),
    );
    agree(&mut phone);
    let screen = read_access(&mut phone);
    assert_eq!(phone.paths(), ["PUT /me/consents/terms"]);
    assert_eq!(screen.unwrap().step, Step::Contact);
    assert_eq!(phone.app.auth.entry.agreed_version(), "1.4");

    let mut refused = World::new(
        &signed_in(),
        router(vec![
            (
                "PUT /me/consents/terms",
                terms_answer(json!({ "botAccess": null, "botAccessError": { "code": "FORBIDDEN" } })),
            ),
            ("POST /me/bot-access", access("WAITLISTED")),
        ]),
    );
    agree(&mut refused);
    let screen = read_access(&mut refused);
    assert_eq!(refused.paths(), ["PUT /me/consents/terms", "POST /me/bot-access"]);
    assert_eq!(screen.unwrap().kind, crate::features::auth::AccessKind::Waiting);
    assert_eq!(refused.app.auth.entry.agreed_version(), "1.4");

    let mut unknown = World::new(
        &signed_in(),
        router(vec![
            (
                "PUT /me/consents/terms",
                terms_answer(json!({
                    "botAccess": { "status": "ADMITTED", "phoneVerified": true },
                    "botAccessError": { "code": "NOPE" }
                })),
            ),
            ("GET /me/consents", consent(terms())),
            ("GET /me/bot-access", access("WAITLISTED")),
        ]),
    );
    agree(&mut unknown);
    let screen = read_access(&mut unknown);
    assert_eq!(unknown.paths(), ["PUT /me/consents/terms", "GET /me/consents", "GET /me/bot-access"]);
    assert_eq!(screen.unwrap().kind, crate::features::auth::AccessKind::Waiting);
}

fn server_rounds(world: &World) -> Vec<String> {
    world
        .paths()
        .into_iter()
        .filter(|path| !path.ends_with("exact-auth:") && !path.contains("/start?"))
        .collect()
}

fn signed_in_ok(reply: Reply) {
    let Reply::Answer(Ok(value)) = reply else {
        panic!("expected a sign-in answer, got {reply:?}")
    };
    let parsed = crate::shared::testing::shape_json("SignInReply", &value);
    assert_eq!(parsed["ok"], json!(true));
}

fn google_return(extra: Value, routes: Vec<(&'static str, Outcome)>) -> World {
    let exchange = verify_body(extra);
    let mut world = World::new(&[], move |r: &Request| {
        let path = r.url.replace(BASE, "");
        if path.contains("/start") {
            return Some(reply(
                200,
                json!({ "data": { "authorizationUrl": "https://accounts.google.com/o/oauth2/v2/auth?client_id=g&state=s1", "state": "s1", "expiresAt": "x" } }),
            ));
        }
        if r.is_auth() {
            return Some(Outcome::Response(Response {
                status: 200,
                headers: vec![],
                body: b"push://auth/callback?code=c1&state=s1".to_vec(),
            }));
        }
        let key = format!("{} {}", r.method, path);
        if key == "POST /auth/exchange" {
            return Some(exchange.clone());
        }
        Some(
            routes
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, outcome)| outcome.clone())
                .unwrap_or_else(|| reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } }))),
        )
    });
    signed_in_ok(world.run(OAuthSignIn::new(Provider::Google)));
    let posted = world.calls.iter().find(|call| call.path == "/auth/exchange").unwrap();
    assert_eq!(posted.body["profilePublic"], json!(false));
    world
}

fn apple_return(extra: Value) -> World {
    let exchange = verify_body(extra);
    let mut world = World::new(&[], move |r: &Request| {
        let key = format!("{} {}", r.method, r.url.replace(BASE, ""));
        Some(if key == "POST /auth/apple/native" {
            exchange.clone()
        } else {
            reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "" } }))
        })
    });
    let credential = json!({
        "type": "identity",
        "id": "",
        "configURL": APPLE_CONFIG_URL,
        "isAutoSelected": false,
        "token": { "authorization": { "id_token": "apple-jwt" } },
        "handle": "h"
    });
    world.native = Box::new(move |_: &Request| {
        Some(Outcome::Response(Response {
            status: 200,
            headers: vec![],
            body: credential.to_string().into_bytes(),
        }))
    });
    signed_in_ok(world.run(AppleSignIn::default()));
    let posted = world.calls.iter().find(|call| call.path == "/auth/apple/native").unwrap();
    assert_eq!(posted.body["profilePublic"], json!(false));
    world
}

#[test]
fn a_country_link_keeps_terms_and_bot_access_so_the_next_step_is_the_terms() {
    let mut body = carried_fields("NONE", true, false);
    body["country"] = json!("US");
    let mut world = World::new(&signed_in(), router(vec![("PUT /me/contact/country", reply(200, json!({ "data": body })))]));
    let linked = phone_of(world.run(LinkCountry::new("US".into())));
    assert!(linked.ok, "{}", linked.message);
    assert_eq!(world.calls[0].body, json!({ "country": "US" }));
    assert_eq!(read_access(&mut world).unwrap().step, Step::Terms);
    assert_eq!(world.paths(), ["PUT /me/contact/country"]);
}

fn refused_country(me: Outcome) -> (PhoneReply, Vec<String>) {
    let mut world = World::new(
        &signed_in(),
        router(vec![
            (
                "PUT /me/contact/country",
                reply(403, json!({ "error": { "code": "PHONE_REQUIRED", "message": "phone" } })),
            ),
            ("GET /auth/me", me),
        ]),
    );
    let linked = phone_of(world.run(LinkCountry::new("US".into())));
    (linked, world.paths())
}

#[test]
fn a_refused_country_asks_for_a_phone_from_apple_or_google_and_for_a_sign_in_otherwise() {
    for provider in ["apple", "google"] {
        let (linked, paths) = refused_country(reply(200, json!({ "data": { "provider": provider } })));
        assert_eq!(linked.kind, "needs-phone", "{provider}");
        assert_eq!(paths, ["PUT /me/contact/country", "GET /auth/me"]);
    }
    let (linked, paths) = refused_country(reply(200, json!({ "data": { "provider": "github" } })));
    assert_eq!(linked.kind, "needs-login");
    assert_eq!(paths, ["PUT /me/contact/country", "GET /auth/me"]);
    let (linked, paths) = refused_country(reply(500, json!({ "error": { "code": "INTERNAL", "message": "down" } })));
    assert_eq!(linked.kind, "needs-phone");
    assert_eq!(paths, ["PUT /me/contact/country", "GET /auth/me"]);
}

fn link(body: Value, routes: Vec<(&'static str, Outcome)>) -> World {
    let mut routes = routes;
    routes.insert(0, ("POST /me/contact/phone", reply(200, json!({ "data": body }))));
    let mut world = World::new(&signed_in(), router(routes));
    let linked = phone_of(world.run(LinkPhone {
        phone: "+821012345678".into(),
        code: "123456".into(),
    }));
    assert!(linked.ok);
    assert_eq!(world.calls[0].body, json!({ "phone": "+821012345678", "code": "123456" }));
    world
}

#[test]
fn a_link_and_a_social_return_are_one_round_and_absent_fields_keep_today() {
    let carried = json!({
        "created": true,
        "terms": { "version": "1.4", "termsValid": true, "age14At": "a", "serviceTermsAt": "b", "privacyAt": "c" },
        "botAccess": { "status": "ADMITTED", "phoneVerified": true }
    });
    let mut linked = link(carried.clone(), vec![]);
    assert_eq!(server_rounds(&linked), ["POST /me/contact/phone"]);
    assert_eq!(read_access(&mut linked).unwrap().kind, crate::features::auth::AccessKind::Admitted);
    assert_eq!(server_rounds(&linked), ["POST /me/contact/phone"]);

    let mut google = google_return(carried.clone(), vec![]);
    assert_eq!(server_rounds(&google), ["POST /auth/exchange"]);
    assert_eq!(read_access(&mut google).unwrap().kind, crate::features::auth::AccessKind::Admitted);
    assert_eq!(server_rounds(&google), ["POST /auth/exchange"]);

    let mut apple = apple_return(carried);
    assert_eq!(server_rounds(&apple), ["POST /auth/apple/native"]);
    assert_eq!(read_access(&mut apple).unwrap().kind, crate::features::auth::AccessKind::Admitted);
    assert_eq!(server_rounds(&apple), ["POST /auth/apple/native"]);

    let mut linked_today = link(
        json!({ "phone": "+821012345678" }),
        vec![("GET /me/consents", consent(terms())), ("GET /me/bot-access", access("ADMITTED"))],
    );
    assert_eq!(read_access(&mut linked_today).unwrap().kind, crate::features::auth::AccessKind::Admitted);
    assert_eq!(
        server_rounds(&linked_today),
        ["POST /me/contact/phone", "GET /me/consents", "GET /me/bot-access"]
    );

    let mut social_today = google_return(
        json!({ "created": true }),
        vec![
            ("PATCH /me/settings", reply(200, json!({ "data": { "profilePublic": false } }))),
            ("GET /me/consents", consent(terms())),
            ("GET /me/bot-access", access("ADMITTED")),
        ],
    );
    assert_eq!(server_rounds(&social_today), ["POST /auth/exchange"]);
    assert_eq!(read_access(&mut social_today).unwrap().kind, crate::features::auth::AccessKind::Admitted);
    assert_eq!(
        server_rounds(&social_today),
        ["POST /auth/exchange", "PATCH /me/settings", "GET /me/consents", "GET /me/bot-access"]
    );

    let mut terms_today = World::new(
        &signed_in(),
        router(vec![
            ("PUT /me/consents/terms", terms_answer(json!({}))),
            ("GET /me/consents", consent(terms())),
            ("GET /me/bot-access", access("ADMITTED")),
        ]),
    );
    agree(&mut terms_today);
    assert_eq!(terms_today.calls[0].body["joinBot"], json!(true));
    assert_eq!(read_access(&mut terms_today).unwrap().kind, crate::features::auth::AccessKind::Admitted);
    assert_eq!(terms_today.paths(), ["PUT /me/consents/terms", "GET /me/consents", "GET /me/bot-access"]);
}

fn stale_terms() -> Value {
    let mut stale = terms();
    stale["termsValid"] = json!(false);
    stale
}

fn redeem_ok() -> Outcome {
    reply(200, json!({ "data": { "status": "ADMITTED", "phoneVerified": true } }))
}

#[test]
fn a_kept_invite_follows_the_known_seat_after_the_terms() {
    let mut admitted = World::new(
        &with(&[("invite", "INV1")]),
        router(vec![
            ("GET /me/consents", consent(stale_terms())),
            ("GET /me/bot-access", access("ADMITTED")),
            ("PUT /me/consents/terms", consent(terms())),
        ]),
    );
    assert_eq!(read_access(&mut admitted).unwrap().step, Step::Terms);
    agree(&mut admitted);
    let screen = read_access(&mut admitted);
    assert!(admitted.paths().iter().all(|path| !path.contains("redeem")));
    assert!(crate::shared::infra::secret::kept(&admitted.store, crate::shared::infra::constants::INVITE_SECRET).is_none());
    assert_eq!(screen.unwrap().kind, crate::features::auth::AccessKind::Admitted);

    let mut waiting = World::new(
        &with(&[("invite", "INV1")]),
        router(vec![
            ("GET /me/consents", consent(stale_terms())),
            ("GET /me/bot-access", access("WAITLISTED")),
            ("PUT /me/consents/terms", consent(terms())),
            (
                "POST /me/bot-access/redeem",
                reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "NOT_FOUND" } })),
            ),
        ]),
    );
    assert_eq!(read_access(&mut waiting).unwrap().step, Step::Terms);
    agree(&mut waiting);
    let screen = read_access(&mut waiting);
    assert!(waiting.paths().iter().all(|path| path != "POST /me/bot-access"));
    assert_eq!(screen.unwrap().kind, crate::features::auth::AccessKind::Waiting);

    let mut created = World::new(
        &with(&[("invite", "INV1")]),
        router(vec![
            ("GET /me/consents", consent(stale_terms())),
            ("GET /me/bot-access", access("NONE")),
            ("PUT /me/consents/terms", consent(terms())),
            ("POST /me/bot-access/redeem", redeem_ok()),
        ]),
    );
    assert_eq!(read_access(&mut created).unwrap().step, Step::Terms);
    let before = created.paths().len();
    agree(&mut created);
    let screen = read_access(&mut created);
    let after: Vec<_> = created.paths().into_iter().skip(before).collect();
    assert_eq!(after, vec!["PUT /me/consents/terms".to_string(), "POST /me/bot-access/redeem".to_string()]);
    assert_eq!(screen.unwrap().kind, crate::features::auth::AccessKind::Admitted);
}
