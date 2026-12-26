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
    let (paths, screen) = run(
        json!({ "created": true, "terms": { "version": "1.4", "termsValid": true }, "botAccess": { "status": "ADMITTED", "phoneVerified": true } }),
        vec![("PATCH /me/settings", reply(200, json!({ "data": { "profilePublic": false } })))],
    );
    assert_eq!(paths, ["POST /auth/phone/verify", "PATCH /me/settings"]);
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
