use super::*;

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
            (
                "POST /me/bot-access/redeem",
                reply(200, json!({ "data": { "status": "ADMITTED", "phoneVerified": true } })),
            ),
        ]),
    );
    agree(&mut invited);
    assert!(invited.calls[0].body.get("joinBot").is_none());
    let screen = read_access(&mut invited);
    assert_eq!(invited.paths(), ["PUT /me/consents/terms", "POST /me/bot-access/redeem"]);
    assert_eq!(invited.calls[1].body, json!({ "code": "INV1" }));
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
