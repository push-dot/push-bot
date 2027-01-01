use crate::features::auth::LinkPhone;
use std::cell::Cell;
use std::rc::Rc;

use exact_runner::{Outcome, Request};
use serde_json::{json, Value};

use super::*;
use crate::app::world::{signed_in, Lane, World, BASE};
use crate::features::auth::{session_lost, SessionEnd, Step};
use crate::shared::testing::{header, reply};

fn terms() -> Value {
    json!({ "version": "1.3", "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x", "marketing": false, "marketingAt": null })
}

fn consent(terms: Value) -> Outcome {
    reply(200, json!({ "data": { "updatedAt": null, "terms": terms } }))
}

fn access(status: &str) -> Outcome {
    reply(
        200,
        json!({ "data": { "status": status, "source": null, "invitesLeft": 0, "phoneVerified": true, "joinedAt": null, "admittedAt": null } }),
    )
}

fn error(status: u16, code: &str) -> Outcome {
    error_with(status, code, code, Value::Null)
}

fn error_with(status: u16, code: &str, message: &str, details: Value) -> Outcome {
    reply(status, json!({ "error": { "code": code, "message": message, "details": details } }))
}

fn empty() -> Outcome {
    reply(204, Value::Null)
}

fn router(routes: Vec<(&'static str, Outcome)>) -> impl FnMut(&Request) -> Option<Outcome> {
    move |r| {
        let key = format!("{} {}", r.method, r.url.replace(BASE, ""));
        Some(
            routes
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, o)| o.clone())
                .unwrap_or_else(|| error(404, "NOT_FOUND")),
        )
    }
}

fn with(extra: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    let mut secrets = signed_in();
    secrets.extend(extra.iter().map(|(n, v)| (*n, v.to_string())));
    secrets
}

fn access_of_reply(reply: Reply) -> Result<Access, ApiFailure> {
    match reply {
        Reply::Access(access) => access,
        other => panic!("expected access, got {other:?}"),
    }
}

fn phone_of(reply: Reply) -> PhoneReply {
    match reply {
        Reply::Phone(phone) => phone,
        other => panic!("expected a phone reply, got {other:?}"),
    }
}

fn read_access(world: &mut World) -> Result<Access, ApiFailure> {
    access_of_reply(world.run(AccessFlow::default()))
}

#[test]
fn no_session_is_the_phone_step_and_asks_nothing() {
    let mut world = World::new(&[], router(vec![]));
    assert_eq!(read_access(&mut world), Ok(needs_phone()));
    assert!(world.calls.is_empty());
}

#[test]
fn a_session_without_current_terms_is_the_terms_step() {
    let mut old = terms();
    old["version"] = json!("0.9");
    old["termsValid"] = json!(false);
    let mut world = World::new(&signed_in(), router(vec![("GET /me/consents", consent(old))]));
    assert_eq!(
        read_access(&mut world),
        Ok(Access {
            terms_version: "0.9".into(),
            ..needs_consent()
        })
    );
    assert_eq!(world.paths(), ["GET /me/consents", "GET /me/bot-access"]);
}

#[test]
fn a_server_terms_valid_true_never_asks_even_for_an_older_version() {
    for version in ["1.1", "1.3", "1.4"] {
        let mut current = terms();
        current["version"] = json!(version);
        current["termsValid"] = json!(true);
        let mut world = World::new(
            &signed_in(),
            router(vec![("GET /me/consents", consent(current)), ("GET /me/bot-access", access("ADMITTED"))]),
        );
        assert_eq!(read_access(&mut world).unwrap().kind, AccessKind::Admitted, "version {version}");
    }
}

#[test]
fn an_older_server_without_terms_valid_ignores_the_stored_version() {
    let mut old = terms();
    old["version"] = json!("0.9");
    let mut world = World::new(
        &signed_in(),
        router(vec![("GET /me/consents", consent(old)), ("GET /me/bot-access", access("ADMITTED"))]),
    );
    assert_eq!(read_access(&mut world).unwrap().kind, AccessKind::Admitted);
}

#[test]
fn a_failed_read_keeps_the_last_valid_answer_and_does_not_lock_the_account_out() {
    let fail = Rc::new(Cell::new(false));
    let failing = fail.clone();
    let mut world = World::new(&signed_in(), move |request: &Request| {
        let path = request.url.replace(BASE, "");
        if path == "/me/consents" {
            let mut current = terms();
            current["termsValid"] = json!(true);
            return Some(if failing.get() { error(503, "DOWN") } else { consent(current) });
        }
        if path == "/me/bot-access" {
            return Some(access(if failing.get() { "ADMITTED" } else { "WAITLISTED" }));
        }
        Some(error(404, "NOT_FOUND"))
    });
    assert_eq!(read_access(&mut world).unwrap().kind, AccessKind::Waiting);
    recheck(&mut world.app.auth);
    fail.set(true);
    assert_eq!(read_access(&mut world).unwrap().kind, AccessKind::Admitted);
    assert_eq!(world.paths().iter().filter(|path| *path == "GET /me/bot-access").count(), 2);
}

#[test]
fn an_admitted_account_goes_in_and_sends_the_push_bot_header() {
    let mut world = World::new(
        &signed_in(),
        router(vec![("GET /me/consents", consent(terms())), ("GET /me/bot-access", access("ADMITTED"))]),
    );
    let admitted = read_access(&mut world).unwrap();
    assert_eq!((admitted.kind.as_str(), admitted.step, admitted.invite_failed), ("admitted", Step::None, false));
    assert!(world.calls.iter().all(|c| c.headers.contains(&("X-Client-App".into(), "push-bot".into()))));
    assert!(world.calls.iter().all(|c| c.headers.contains(&("X-Client-Version".into(), "1.0.0".into()))));
}

#[test]
fn a_social_account_without_a_verified_phone_owes_the_contact_step_before_it_lines_up_or_redeems() {
    let unverified = reply(
        200,
        json!({ "data": { "status": "NONE", "source": null, "invitesLeft": 0, "phoneVerified": false, "joinedAt": null, "admittedAt": null } }),
    );
    let mut world = World::new(
        &with(&[("invite", "INV1")]),
        router(vec![("GET /me/consents", consent(terms())), ("GET /me/bot-access", unverified)]),
    );
    assert_eq!(read_access(&mut world), Ok(needs_contact()));
    assert_eq!(world.paths(), ["GET /me/consents", "GET /me/bot-access"]);
}

#[test]
fn linking_a_phone_posts_it_with_the_code_and_a_taken_number_says_so() {
    let mut world = World::new(
        &signed_in(),
        router(vec![("POST /me/contact/phone", reply(200, json!({ "data": { "phone": "+821012345678" } })))]),
    );
    let linked = phone_of(world.run(LinkPhone {
        phone: "+821012345678".into(),
        code: "123456".into(),
    }));
    assert!(linked.ok);
    assert_eq!(world.calls[0].body, json!({ "phone": "+821012345678", "code": "123456" }));
    let mut taken = World::new(
        &signed_in(),
        router(vec![(
            "POST /me/contact/phone",
            error_with(409, "PHONE_TAKEN", "this phone belongs to another account", json!({ "conflict": "PHONE" })),
        )]),
    );
    let refused = phone_of(taken.run(LinkPhone {
        phone: "+821012345678".into(),
        code: "123456".into(),
    }));
    assert_eq!((refused.ok, refused.kind), (false, "taken"));
}

#[test]
fn the_review_demo_number_and_code_pass_the_contact_step_and_enter() {
    let unverified = reply(
        200,
        json!({ "data": { "status": "NONE", "source": null, "invitesLeft": 0, "phoneVerified": false, "joinedAt": null, "admittedAt": null } }),
    );
    let verified = Rc::new(Cell::new(false));
    let flag = verified.clone();
    let mut world = World::new(&signed_in(), move |r| {
        let key = format!("{} {}", r.method, r.url.replace(BASE, ""));
        match key.as_str() {
            "GET /me/consents" => Some(consent(terms())),
            "GET /me/bot-access" => Some(if flag.get() { access("ADMITTED") } else { unverified.clone() }),
            "POST /auth/phone/send" => Some(reply(200, json!({ "data": { "cooldownSeconds": 60, "expiresAt": "x" } }))),
            "POST /me/contact/phone" => {
                flag.set(true);
                Some(reply(200, json!({ "data": { "phone": "+821055550000" } })))
            }
            _ => Some(error(404, "NOT_FOUND")),
        }
    });
    assert_eq!(read_access(&mut world), Ok(needs_contact()));
    let sent = phone_of(world.run(SendCode("+821055550000".into())));
    assert!(sent.ok);
    let linked = phone_of(world.run(LinkPhone {
        phone: "+821055550000".into(),
        code: "246810".into(),
    }));
    assert!(linked.ok);
    assert_eq!(world.calls.last().unwrap().body, json!({ "phone": "+821055550000", "code": "246810" }));
    assert_eq!(read_access(&mut world).unwrap().kind, AccessKind::Admitted);
}

#[test]
fn a_new_account_asks_for_a_seat_and_is_admitted_when_one_is_open() {
    let mut world = World::new(
        &signed_in(),
        router(vec![
            ("GET /me/consents", consent(terms())),
            ("GET /me/bot-access", access("NONE")),
            ("POST /me/bot-access", access("ADMITTED")),
        ]),
    );
    assert_eq!(read_access(&mut world).unwrap().kind, AccessKind::Admitted);
    assert_eq!(world.paths(), ["GET /me/consents", "GET /me/bot-access", "POST /me/bot-access"]);
}

#[test]
fn a_full_house_puts_the_account_on_the_waiting_list_and_a_waiting_account_is_not_applied_again() {
    let mut full = World::new(
        &signed_in(),
        router(vec![
            ("GET /me/consents", consent(terms())),
            ("GET /me/bot-access", access("NONE")),
            ("POST /me/bot-access", access("WAITLISTED")),
        ]),
    );
    assert_eq!(read_access(&mut full).unwrap().kind, AccessKind::Waiting);
    let mut waiting = World::new(
        &signed_in(),
        router(vec![("GET /me/consents", consent(terms())), ("GET /me/bot-access", access("WAITLISTED"))]),
    );
    assert_eq!(read_access(&mut waiting).unwrap().kind, AccessKind::Waiting);
    assert!(!waiting.paths().contains(&"POST /me/bot-access".into()));
}

#[test]
fn a_saved_invite_is_redeemed_before_any_seat_is_asked_for_then_forgotten() {
    let mut world = World::new(
        &with(&[("invite", "ABCD1234")]),
        router(vec![
            ("GET /me/consents", consent(terms())),
            ("GET /me/bot-access", access("NONE")),
            ("POST /me/bot-access/redeem", access("ADMITTED")),
        ]),
    );
    assert_eq!(read_access(&mut world).unwrap().kind, AccessKind::Admitted);
    assert_eq!(world.paths(), ["GET /me/consents", "GET /me/bot-access", "POST /me/bot-access/redeem"]);
    assert_eq!(world.calls[2].body, json!({ "code": "ABCD1234" }));
    assert_eq!(world.store.get("invite"), None);
}

#[test]
fn a_used_invite_is_dropped_and_the_account_still_lines_up_for_a_seat_with_a_note() {
    let mut world = World::new(
        &with(&[("invite", "ABCD1234")]),
        router(vec![
            ("GET /me/consents", consent(terms())),
            ("GET /me/bot-access", access("NONE")),
            ("POST /me/bot-access/redeem", error(409, "INVITE_USED")),
            ("POST /me/bot-access", access("WAITLISTED")),
        ]),
    );
    assert_eq!(
        read_access(&mut world),
        Ok(Access {
            terms_version: "1.3".into(),
            ..access_of(BotAccessStatus::Waitlisted, true)
        })
    );
    assert_eq!(world.store.get("invite"), None);
}

#[test]
fn a_network_or_rate_limited_redeem_keeps_the_invite_and_fails_the_read() {
    for refused in [error(503, "DOWN"), error(429, "RATE_LIMITED")] {
        let mut world = World::new(
            &with(&[("invite", "ABCD1234")]),
            router(vec![
                ("GET /me/consents", consent(terms())),
                ("GET /me/bot-access", access("NONE")),
                ("POST /me/bot-access/redeem", refused),
            ]),
        );
        assert!(read_access(&mut world).is_err());
        assert_eq!(world.store.get("invite"), Some("ABCD1234"));
    }
}

#[test]
fn a_refused_refresh_clears_the_session_reads_signed_out_and_sends_no_unauthenticated_bot_access() {
    for (code, want) in [
        ("REFRESH_EXPIRED", Some(SessionEnd::Expired)),
        ("REFRESH_REVOKED", Some(SessionEnd::Expired)),
        ("SESSION_REPLACED", Some(SessionEnd::Replaced)),
        ("INVALID_GRANT", None),
    ] {
        let mut world = World::new(
            &signed_in(),
            router(vec![
                ("GET /me/consents", error(401, "UNAUTHORIZED")),
                ("GET /me/bot-access", error(401, "UNAUTHORIZED")),
                ("POST /auth/refresh", error_with(401, code, "invalid refresh token", Value::Null)),
            ]),
        );
        let access = read_access(&mut world).unwrap();
        assert_eq!((access.kind, access.step.as_str()), (AccessKind::SignedOut, ""), "{code}");
        assert_eq!(access.session_end, want, "{code}");
        assert_eq!(world.store.get("session"), None, "{code}");
        assert_eq!(world.paths(), ["GET /me/consents", "GET /me/bot-access", "POST /auth/refresh"], "{code}");
        assert!(!world
            .calls
            .iter()
            .any(|c| { c.path.ends_with("/me/bot-access") && !c.headers.iter().any(|(name, _)| name == "Authorization") }));
    }
}

#[test]
fn a_refused_refresh_without_a_code_is_still_an_expiry_for_an_old_server() {
    let mut world = World::new(
        &signed_in(),
        router(vec![
            ("GET /me/consents", error(401, "UNAUTHORIZED")),
            ("GET /me/bot-access", error(401, "UNAUTHORIZED")),
            ("POST /auth/refresh", reply(401, json!({ "error": { "message": "expired", "details": null } }))),
        ]),
    );
    let access = read_access(&mut world).unwrap();
    assert_eq!(access.session_end, Some(SessionEnd::Expired));
    assert_eq!(world.store.get("session"), None);
}

#[test]
fn an_admitted_person_is_not_asked_again_until_the_session_ends() {
    let mut world = World::new(
        &signed_in(),
        router(vec![
            ("GET /me/consents", consent(terms())),
            ("GET /me/bot-access", access("ADMITTED")),
            ("POST /auth/logout", empty()),
        ]),
    );
    read_access(&mut world).unwrap();
    read_access(&mut world).unwrap();
    assert_eq!(world.paths(), ["GET /me/consents", "GET /me/bot-access"]);
    assert_eq!(world.run(SignOut::default()), Reply::SignedOut);
    let signed_out = read_access(&mut world).unwrap();
    assert_eq!(signed_out.kind, AccessKind::SignedOut);
    assert!(signed_out.session_end.is_none());
}

#[test]
fn signing_out_removes_this_apps_push_device_and_sends_its_token_with_the_logout() {
    for routes in [
        vec![("POST /me/devices/unregister", empty()), ("POST /auth/logout", empty())],
        vec![("POST /auth/logout", empty())],
    ] {
        let mut world = World::new(&with(&[("push-token", "tok-1")]), router(routes));
        world.run(SignOut::default());
        assert_eq!(world.paths(), ["POST /me/devices/unregister", "POST /auth/logout"]);
        assert_eq!(world.calls[0].body, json!({ "token": "tok-1" }));
        assert_eq!(world.calls[1].body, json!({ "refreshToken": "r", "app": "push-bot", "pushToken": "tok-1" }));
        assert_eq!(world.store.get("push-token"), None);
    }
}

#[test]
fn signing_out_during_a_token_refresh_logs_out_with_the_rotated_token_not_the_spent_one() {
    let open = Rc::new(Cell::new(false));
    let gate = open.clone();
    let mut world = World::new(&signed_in(), move |r: &Request| {
        if r.url.ends_with("/auth/refresh") {
            return gate
                .get()
                .then(|| reply(200, json!({ "data": { "accessToken": "a2", "refreshToken": "r2", "expiresIn": 900 } })));
        }
        Some(if header(r, "Authorization") == Some("Bearer a") && r.url.ends_with("/me/consents") {
            error(401, "UNAUTHORIZED")
        } else {
            empty()
        })
    });
    world.spawn(AccessFlow::default());
    world.settle();
    let out = world.spawn(SignOut::default());
    world.settle();
    assert!(!world.done.contains_key(&out));
    open.set(true);
    world.settle();
    let logout = world.calls.iter().find(|c| c.path == "/auth/logout").unwrap();
    assert_eq!(logout.body, json!({ "refreshToken": "r2", "app": "push-bot" }));
}

#[test]
fn a_sign_out_waits_no_longer_than_its_timeout_for_a_refresh_that_hangs() {
    let mut world = World::new(&signed_in(), |r: &Request| match r.url.rsplit('/').next() {
        Some("refresh") => None,
        Some("consents") => Some(error(401, "UNAUTHORIZED")),
        _ => Some(empty()),
    });
    world.spawn(AccessFlow::default());
    world.settle();
    let out = world.spawn(SignOut::default());
    world.advance(4_999.0);
    assert!(!world.done.contains_key(&out));
    world.advance(1.0);
    assert_eq!(world.done.get(&out), Some(&Reply::SignedOut));
    assert_eq!(
        world.calls.iter().find(|c| c.path == "/auth/logout").unwrap().body,
        json!({ "refreshToken": "r", "app": "push-bot" })
    );
}

#[test]
fn signing_out_starts_no_refresh_of_its_own_so_the_logout_carries_the_refresh_token_it_read() {
    let mut world = World::new(&with(&[("push-token", "tok-1")]), |r: &Request| {
        Some(if r.url.ends_with("/auth/refresh") {
            reply(200, json!({ "data": { "accessToken": "a2", "refreshToken": "r2", "expiresIn": 900 } }))
        } else if r.method == "DELETE" {
            error(401, "UNAUTHORIZED")
        } else {
            empty()
        })
    });
    world.run(SignOut::default());
    assert!(!world.calls.iter().any(|c| c.path == "/auth/refresh"));
    assert_eq!(
        world.calls.last().unwrap().body,
        json!({ "refreshToken": "r", "app": "push-bot", "pushToken": "tok-1" })
    );
}

#[test]
fn signing_out_without_a_push_token_still_names_push_bot() {
    let mut world = World::new(&signed_in(), router(vec![("POST /auth/logout", empty())]));
    world.run(SignOut::default());
    assert_eq!(world.paths(), ["POST /auth/logout"]);
    assert_eq!(world.calls[0].body, json!({ "refreshToken": "r", "app": "push-bot" }));
}

#[test]
fn signing_out_removes_the_files_shared_from_this_account_and_forgets_a_saved_invite() {
    let mut world = World::new(&with(&[("invite", "ABCD1234")]), router(vec![("POST /auth/logout", empty())]));
    for file in [
        "app:/cache/share/a1/이력서.pdf",
        "app:/cache/share/a1",
        "app:/cache/share/b2/r.pdf",
        "app:/cache/share/b2",
        "app:/tmp/upload/x",
    ] {
        world.files.insert(file.into(), ());
    }
    world.run(SignOut::default());
    assert_eq!(world.files.keys().collect::<Vec<_>>(), ["app:/tmp/upload/x"]);
    assert_eq!(world.store.get("invite"), None);
}

#[test]
fn sign_out_forgets_the_session_even_when_the_server_cannot_be_reached() {
    let mut world = World::new(&signed_in(), router(vec![("POST /auth/logout", error(503, "DOWN"))]));
    world.run(SignOut::default());
    assert_eq!(world.store.get("session"), None);
}

#[test]
fn a_deleted_account_leaves_no_session_invite_push_token_or_shared_file_and_asks_nothing_more() {
    let mut world = World::new(&with(&[("invite", "ABCD1234"), ("push-token", "tok-1")]), router(vec![]));
    world.files.insert("app:/cache/share/a1/r.pdf".into(), ());
    world.files.insert("app:/cache/share/a1".into(), ());
    assert_eq!(world.run(AccountDeleted::default()), Reply::SignedOut);
    assert_eq!(
        [world.store.get("session"), world.store.get("invite"), world.store.get("push-token")],
        [None, None, None]
    );
    assert!(world.files.is_empty());
    assert!(world.calls.is_empty());
}

#[test]
fn a_waiting_person_is_re_read_only_after_the_wait_a_recheck_or_a_new_invite() {
    let mut world = World::new(
        &signed_in(),
        router(vec![("GET /me/consents", consent(terms())), ("GET /me/bot-access", access("WAITLISTED"))]),
    );
    read_access(&mut world).unwrap();
    read_access(&mut world).unwrap();
    assert_eq!(world.calls.len(), 2);
    recheck(&mut world.app.auth);
    read_access(&mut world).unwrap();
    assert_eq!(world.calls.len(), 4);
    world.now += 29_999.0;
    read_access(&mut world).unwrap();
    assert_eq!(world.calls.len(), 4);
    world.now += 1.0;
    read_access(&mut world).unwrap();
    assert_eq!(world.calls.len(), 6);
    assert_eq!(
        open_link(&mut world.app.auth, &mut world.store, "pushbot://invite/abcd1234").as_deref(),
        Some("/")
    );
    read_access(&mut world).unwrap();
    assert_eq!(world.calls.len(), 9);
}

#[test]
fn sending_a_code_reports_when_the_next_one_may_be_asked_for() {
    let mut world = World::new(
        &[],
        router(vec![(
            "POST /auth/phone/send",
            reply(200, json!({ "data": { "cooldownSeconds": 60, "expiresAt": "x" } })),
        )]),
    );
    let sent = phone_of(world.run(SendCode("+821012345678".into())));
    assert_eq!((sent.ok, sent.retry_after_sec), (true, 60.0));
    assert_eq!(world.calls[0].body, json!({ "phone": "+821012345678" }));
}

#[test]
fn a_send_inside_the_cooldown_carries_the_server_wait() {
    let mut world = World::new(
        &[],
        router(vec![(
            "POST /auth/phone/send",
            error_with(429, "RATE_LIMITED", "slow down", json!({ "retryAfterSec": 30 })),
        )]),
    );
    let sent = phone_of(world.run(SendCode("+821012345678".into())));
    assert_eq!((sent.ok, sent.kind, sent.retry_after_sec), (false, "cooldown", 30.0));
}

fn verify(route: Outcome) -> (PhoneReply, Option<String>) {
    let mut world = World::new(&[], router(vec![("POST /auth/phone/verify", route)]));
    let reply = phone_of(world.run(VerifyCode {
        phone: "+821012345678".into(),
        code: "123456".into(),
    }));
    (reply, world.store.get("session").map(str::to_string))
}

#[test]
fn a_right_code_that_cancels_a_deletion_is_told_and_a_refresh_is_not() {
    let session = |restored: bool| {
        reply(
            200,
            json!({ "data": { "accessToken": "A", "refreshToken": "R", "expiresIn": 900, "restored": restored } }),
        )
    };
    let mut world = World::new(&[], router(vec![("POST /auth/phone/verify", session(true))]));
    world.run(VerifyCode {
        phone: "+821012345678".into(),
        code: "123456".into(),
    });
    assert_eq!(world.app.auth.restored, Some(world.app.auth.sessions.sign_in()));
    let mut world = World::new(&signed_in(), move |r: &Request| match r.url.rsplit('/').next() {
        Some("refresh") => Some(session(true)),
        Some("consents") => Some(error(401, "UNAUTHORIZED")),
        _ => Some(empty()),
    });
    world.spawn(AccessFlow::default());
    world.settle();
    assert!(world.calls.iter().any(|c| c.path == "/auth/refresh"));
    assert_eq!(world.app.auth.restored, None);
}

#[test]
fn a_right_code_saves_the_session_and_a_wrong_or_expired_one_says_so_in_the_fo_mobile_words() {
    let (good, session) = verify(reply(
        200,
        json!({ "data": { "accessToken": "A", "refreshToken": "R", "expiresIn": 900, "created": true, "user": { "id": "u" } } }),
    ));
    assert!(good.ok);
    assert!(session.unwrap().contains(r#""accessToken":"A""#));
    let (empty, session) = verify(reply(200, json!({ "data": { "created": true } })));
    assert!(!empty.ok);
    assert_eq!(session, None);
    let (wrong, session) = verify(error(400, "PHONE_CODE_INVALID"));
    assert_eq!(
        (wrong.ok, wrong.kind, wrong.message.as_str()),
        (false, "invalid", "인증번호가 맞지 않아요. 다시 확인해 주세요.")
    );
    assert_eq!(session, None);
    let (old, _) = verify(error(400, "PHONE_CODE_EXPIRED"));
    assert_eq!(
        (old.kind, old.message.as_str()),
        ("expired", "인증번호가 만료됐어요. 인증번호를 다시 받아 주세요.")
    );
    let (blocked, _) = verify(error_with(429, "RATE_LIMITED", "too many attempts", Value::Null));
    assert_eq!(blocked.kind, "too-many");
}

#[test]
fn a_new_account_turns_its_profile_private_once_before_the_first_entry_read() {
    let mut world = World::new(
        &[],
        router(vec![
            (
                "POST /auth/phone/verify",
                reply(
                    200,
                    json!({ "data": { "accessToken": "A", "refreshToken": "R", "expiresIn": 900, "created": true } }),
                ),
            ),
            ("PATCH /me/settings", reply(200, json!({ "data": { "profilePublic": false } }))),
            ("GET /me/consents", consent(terms())),
            ("GET /me/bot-access", access("ADMITTED")),
        ]),
    );
    assert!(
        phone_of(world.run(VerifyCode {
            phone: "p".into(),
            code: "c".into(),
        }))
        .ok
    );
    read_access(&mut world).unwrap();
    assert_eq!(
        world.paths(),
        ["POST /auth/phone/verify", "PATCH /me/settings", "GET /me/consents", "GET /me/bot-access"]
    );
    assert_eq!(world.calls[1].body, json!({ "profilePublic": false }));
    let again = world.spawn(AccessFlow::default());
    world.settle();
    assert!(world.done.contains_key(&again));
    assert_eq!(world.paths().iter().filter(|p| *p == "PATCH /me/settings").count(), 1);
}

#[path = "carried_test.rs"]
mod carried_answer;

#[test]
fn an_existing_account_never_touches_its_profile_visibility_on_sign_in() {
    let mut world = World::new(
        &[],
        router(vec![
            (
                "POST /auth/phone/verify",
                reply(
                    200,
                    json!({ "data": { "accessToken": "A", "refreshToken": "R", "expiresIn": 900, "created": false } }),
                ),
            ),
            ("GET /me/consents", consent(terms())),
            ("GET /me/bot-access", access("ADMITTED")),
        ]),
    );
    world.run(VerifyCode {
        phone: "p".into(),
        code: "c".into(),
    });
    read_access(&mut world).unwrap();
    assert_eq!(world.paths(), ["POST /auth/phone/verify", "GET /me/consents", "GET /me/bot-access"]);
}

#[test]
fn a_sign_in_starts_a_new_sign_in_so_the_old_accounts_admission_is_not_kept() {
    let mut world = World::new(
        &signed_in(),
        router(vec![
            ("GET /me/consents", consent(terms())),
            ("GET /me/bot-access", access("ADMITTED")),
            ("POST /auth/logout", empty()),
            (
                "POST /auth/phone/verify",
                reply(200, json!({ "data": { "accessToken": "A", "refreshToken": "R", "expiresIn": 900 } })),
            ),
        ]),
    );
    read_access(&mut world).unwrap();
    world.run(SignOut::default());
    world.run(VerifyCode {
        phone: "p".into(),
        code: "c".into(),
    });
    read_access(&mut world).unwrap();
    assert_eq!(world.paths().iter().filter(|p| *p == "GET /me/bot-access").count(), 2);
}

#[test]
fn agreeing_sends_the_three_required_terms_with_the_marketing_choice_and_the_legal_version() {
    let mut world = World::new(&signed_in(), router(vec![("PUT /me/consents/terms", consent(terms()))]));
    assert_eq!(
        world.run(AgreeTerms {
            marketing: true,
            version: "1.3".into(),
            retried: false,
            country: String::new(),
        }),
        Reply::Agreed {
            ok: true,
            message: String::new(),
            retry: false
        }
    );
    assert_eq!(
        world.calls[0].body,
        json!({ "age14": true, "serviceTerms": true, "privacy": true, "marketing": true, "termsVersion": "1.3", "joinBot": true })
    );
    let mut failing = World::new(&signed_in(), router(vec![("PUT /me/consents/terms", error(500, "X"))]));
    assert_eq!(
        failing.run(AgreeTerms {
            marketing: false,
            version: "1.3".into(),
            retried: false,
            country: String::new(),
        }),
        Reply::Agreed {
            ok: false,
            message: "잠시 후 다시 시도해 주세요.".into(),
            retry: false
        }
    );
}

#[test]
fn agreeing_sends_the_version_the_screen_showed() {
    let mut world = World::new(&signed_in(), router(vec![("PUT /me/consents/terms", consent(terms()))]));
    world.run(AgreeTerms {
        marketing: false,
        version: "1.4".into(),
        retried: false,
        country: String::new(),
    });
    assert_eq!(
        world.calls[0].body,
        json!({ "age14": true, "serviceTerms": true, "privacy": true, "marketing": false, "termsVersion": "1.4", "joinBot": true })
    );
}

#[test]
fn agreeing_sends_a_country_only_when_one_was_picked_and_a_refusal_asks_for_a_korean_number() {
    let mut world = World::new(&signed_in(), router(vec![("PUT /me/consents/terms", consent(terms()))]));
    world.run(AgreeTerms {
        marketing: true,
        version: "1.5".into(),
        retried: false,
        country: "US".into(),
    });
    assert_eq!(world.calls[0].body["country"], json!("US"));
    let mut bare = World::new(&signed_in(), router(vec![("PUT /me/consents/terms", consent(terms()))]));
    bare.run(AgreeTerms {
        marketing: false,
        version: "1.5".into(),
        retried: false,
        country: String::new(),
    });
    assert!(bare.calls[0].body.get("country").is_none());
    let mut refused = World::new(&signed_in(), router(vec![("PUT /me/consents/terms", error(403, "PHONE_REQUIRED"))]));
    assert_eq!(
        refused.run(AgreeTerms {
            marketing: true,
            version: "1.5".into(),
            retried: false,
            country: "US".into(),
        }),
        Reply::Agreed {
            ok: false,
            retry: false,
            message: "지금은 한국 휴대폰 번호가 있어야 시작할 수 있어요.".into(),
        }
    );
}

#[test]
fn a_refused_terms_version_is_read_again_once_then_shows_the_normal_error() {
    let refusal = error_with(400, "VALIDATION_ERROR", "old", json!({ "field": "termsVersion" }));
    let cached = || Some((json!({ "version": "1.4" }), Some(1.0)));
    let mut first = World::new(&signed_in(), router(vec![("PUT /me/consents/terms", refusal.clone())]));
    first.app.auth.legal = cached();
    assert_eq!(
        first.run(AgreeTerms {
            marketing: true,
            version: "1.4".into(),
            retried: false,
            country: String::new(),
        }),
        Reply::Agreed {
            ok: false,
            message: String::new(),
            retry: true,
        }
    );
    assert!(first.app.auth.legal.is_none());
    let mut second = World::new(&signed_in(), router(vec![("PUT /me/consents/terms", refusal)]));
    second.app.auth.legal = cached();
    assert_eq!(
        second.run(AgreeTerms {
            marketing: true,
            version: "1.4".into(),
            retried: true,
            country: String::new(),
        }),
        Reply::Agreed {
            ok: false,
            message: "잠시 후 다시 시도해 주세요.".into(),
            retry: false,
        }
    );
    assert!(second.app.auth.legal.is_some());
    let mut other = World::new(&signed_in(), router(vec![("PUT /me/consents/terms", error(400, "VALIDATION_ERROR"))]));
    other.app.auth.legal = cached();
    assert_eq!(
        other.run(AgreeTerms {
            marketing: false,
            version: "1.4".into(),
            retried: false,
            country: String::new(),
        }),
        Reply::Agreed {
            ok: false,
            message: "잠시 후 다시 시도해 주세요.".into(),
            retry: false,
        }
    );
    assert!(other.app.auth.legal.is_some());
}

#[test]
fn an_invite_link_is_kept_as_its_code_upper_cased_and_opens_bot_home_and_other_links_name_their_path() {
    let mut world = World::new(&[], router(vec![]));
    let mut open = |link: &str| open_link(&mut world.app.auth, &mut world.store, link);
    assert_eq!(open("pushbot://invite/abcd1234").as_deref(), Some("/"));
    assert_eq!(open("pushbot://bots/b1").as_deref(), Some("/bots/b1"));
    assert_eq!(open("pushbot://").as_deref(), Some("/"));
    assert_eq!(open("/my/usage").as_deref(), Some("/my/usage"));
    assert_eq!(open("pushbot://bots/%zz"), None);
    assert_eq!(world.store.get("invite"), Some("ABCD1234"));
}

#[test]
fn a_web_invite_link_opens_home_and_keeps_the_code_like_the_old_one() {
    let mut world = World::new(&[], router(vec![]));
    assert_eq!(
        open_link(&mut world.app.auth, &mut world.store, "https://push.devcyjoon.tech/invite/abcd1234").as_deref(),
        Some("/")
    );
    assert_eq!(world.store.get("invite"), Some("ABCD1234"));
    assert_eq!(
        open_link(&mut world.app.auth, &mut world.store, "https://push.devcyjoon.tech/bots/b1").as_deref(),
        Some("/")
    );
    assert_eq!(world.store.get("invite"), Some("ABCD1234"));
}

#[test]
fn a_keychain_still_locked_at_boot_leaves_access_pending_and_keeps_the_sign_in() {
    let mut world = World::new(
        &[("exact.unavailable.session", String::new())],
        router(vec![("GET /me/consents", consent(terms())), ("GET /me/bot-access", access("ADMITTED"))]),
    );
    let id = world.spawn(AccessFlow::default());
    world.advance(1_000.0);
    assert!(!world.done.contains_key(&id));
    assert!(world.calls.is_empty());
    let stored = signed_in().remove(0).1;
    world.store.set("session", &stored).unwrap();
    world.advance(250.0);
    assert_eq!(access_of_reply(world.done.remove(&id).unwrap()).unwrap().kind, AccessKind::Admitted);
    assert_eq!(world.store.get("session"), Some(stored.as_str()));
}

#[test]
fn on_the_ordered_lane_a_sign_out_and_a_read_waiting_on_a_refresh_are_parked_and_all_finish() {
    let open = Rc::new(Cell::new(false));
    let gate = open.clone();
    let mut world = World::new(&signed_in(), move |r: &Request| {
        if r.url.ends_with("/auth/refresh") {
            return gate
                .get()
                .then(|| reply(200, json!({ "data": { "accessToken": "a2", "refreshToken": "r2", "expiresIn": 900 } })));
        }
        Some(match (header(r, "Authorization"), r.url.rsplit('/').next()) {
            (Some("Bearer a"), _) => error(401, "UNAUTHORIZED"),
            (_, Some("consents")) => consent(terms()),
            (_, Some("bot-access")) => access("ADMITTED"),
            _ => empty(),
        })
    });
    world.lane = Lane::Ordered;
    let first = world.spawn(AccessFlow::default());
    world.settle();
    let out = world.spawn(SignOut::default());
    let second = world.spawn(AccessFlow::default());
    world.settle();
    open.set(true);
    world.settle();
    assert!([first, out, second].iter().all(|id| world.done.contains_key(id)));
    assert_eq!(
        world.calls.iter().find(|c| c.path == "/auth/logout").unwrap().body,
        json!({ "refreshToken": "r2", "app": "push-bot" })
    );
}

fn hung_refresh(world_lane: Lane) -> (World, Rc<Cell<bool>>) {
    let open = Rc::new(Cell::new(false));
    let gate = open.clone();
    let mut world = World::new(&signed_in(), move |r: &Request| match r.url.rsplit('/').next() {
        Some("refresh") => gate
            .get()
            .then(|| reply(200, json!({ "data": { "accessToken": "a2", "refreshToken": "r2", "expiresIn": 900 } }))),
        Some("consents") if header(r, "Authorization") == Some("Bearer a") => Some(error(401, "UNAUTHORIZED")),
        Some("consents") => Some(consent(terms())),
        Some("bot-access") => Some(access("ADMITTED")),
        _ => Some(empty()),
    });
    world.lane = world_lane;
    (world, open)
}

#[test]
fn on_the_ordered_lane_a_sign_out_still_goes_out_five_seconds_after_a_refresh_that_hangs() {
    let (mut world, _) = hung_refresh(Lane::Ordered);
    world.spawn(AccessFlow::default());
    world.settle();
    let out = world.spawn(SignOut::default());
    world.advance(4_999.0);
    assert!(!world.done.contains_key(&out));
    world.advance(1.0);
    assert_eq!(world.done.get(&out), Some(&Reply::SignedOut));
    assert_eq!(
        world.paths(),
        ["GET /me/consents", "GET /me/bot-access", "POST /auth/refresh", "POST /auth/logout"]
    );
}

#[test]
fn a_read_that_owned_a_refresh_and_was_let_go_frees_it_so_later_reads_do_not_wait_on_it_forever() {
    let (mut world, open) = hung_refresh(Lane::Ordered);
    let owner = world.spawn(AccessFlow::default());
    world.settle();
    world.app.library.replies.changed();
    let joined = world.spawn(AccessFlow::default());
    world.settle();
    world.abandon(owner);
    world.settle();
    assert_eq!(access_of_reply(world.done.remove(&joined).unwrap()).unwrap(), session_lost());
    let later = world.spawn(AccessFlow::default());
    world.settle();
    assert_eq!(world.paths().iter().filter(|p| *p == "POST /auth/refresh").count(), 2);
    open.set(true);
    world.settle();
    assert_eq!(access_of_reply(world.done.remove(&later).unwrap()).unwrap().kind, AccessKind::Admitted);
}

#[test]
fn the_refresh_exchange_does_not_queue_behind_the_ordered_lane() {
    let request = crate::features::auth::exchange_request(BASE, "r", "1.0.0", "ko", "");
    assert_ne!(request.http, exact_runner::HttpScheduling::Ordered);
}

#[test]
fn a_sign_out_let_go_after_it_froze_refreshing_leaves_later_reads_able_to_refresh() {
    let (mut world, open) = hung_refresh(Lane::Ordered);
    open.set(true);
    world.hold = Box::new(|call| call == 0);
    let out = world.spawn(SignOut::default());
    world.settle();
    assert!(!world.done.contains_key(&out));
    world.abandon(out);
    world.hold = Box::new(|_| false);
    let read = world.spawn(AccessFlow::default());
    world.settle();
    assert_eq!(access_of_reply(world.done.remove(&read).unwrap()).unwrap().kind, AccessKind::Admitted);
    assert!(world.paths().contains(&"POST /auth/refresh".to_string()));
}

#[test]
fn agreeing_early_sends_no_marketing_choice_and_keeps_the_new_version() {
    let mut world = World::new(&signed_in(), router(vec![("PUT /me/consents/terms", consent(terms()))]));
    let reply = world.run(AgreeTermsEarly(AgreeTerms {
        marketing: false,
        version: "1.4".into(),
        retried: false,
        country: String::new(),
    }));
    assert!(matches!(reply, Reply::Agreed { ok: true, .. }));
    assert_eq!(
        world.calls[0].body,
        json!({ "age14": true, "serviceTerms": true, "privacy": true, "termsVersion": "1.4", "joinBot": true })
    );
    assert_eq!(world.app.auth.entry.agreed_version(), "1.4");
}

#[test]
fn a_refused_early_agreement_keeps_the_old_version() {
    let mut world = World::new(&signed_in(), router(vec![("PUT /me/consents/terms", error(500, "X"))]));
    world.app.auth.entry.agree_to("1.3");
    let reply = world.run(AgreeTermsEarly(AgreeTerms {
        marketing: false,
        version: "1.4".into(),
        retried: false,
        country: String::new(),
    }));
    assert!(matches!(reply, Reply::Agreed { ok: false, .. }));
    assert_eq!(world.app.auth.entry.agreed_version(), "1.3");
}

#[test]
fn every_way_out_forgets_the_account_marks() {
    let seen = || with(&[("terms-seen", "1.4"), ("transfer-notice", "1.0")]);
    let mut world = World::new(&seen(), router(vec![]));
    world.run(SignOut::default());
    assert_eq!(world.store.get("terms-seen"), None, "sign out");
    assert_eq!(world.store.get("transfer-notice"), None, "sign out");
    let mut world = World::new(&seen(), router(vec![]));
    world.run(AccountDeleted::default());
    assert_eq!(world.store.get("terms-seen"), None, "deleted account");
    assert_eq!(world.store.get("transfer-notice"), None, "deleted account");
    for refresh in [
        error_with(401, "SESSION_REPLACED", "invalid refresh token", Value::Null),
        reply(200, json!({ "data": { "accessToken": "a2", "refreshToken": "r2", "expiresIn": 900 } })),
    ] {
        let mut world = World::new(
            &seen(),
            router(vec![
                ("GET /me/consents", error(401, "UNAUTHORIZED")),
                ("GET /me/bot-access", error(401, "UNAUTHORIZED")),
                ("POST /auth/refresh", refresh),
            ]),
        );
        assert_eq!(read_access(&mut world).unwrap().kind, AccessKind::SignedOut);
        assert_eq!(world.store.get("terms-seen"), None, "unauthorized");
        assert_eq!(world.store.get("transfer-notice"), None, "unauthorized");
    }
}

fn told_the_phone(world: &mut World) -> Rc<std::cell::RefCell<Vec<(Value, bool)>>> {
    let told = Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = told.clone();
    world.native = Box::new(move |r| {
        let call: Value = serde_json::from_slice(&r.body).unwrap_or_default();
        seen.borrow_mut().push((call["on"].clone(), call["op"] == "notifications"));
        Some(reply(200, json!({ "ok": true })))
    });
    told
}

#[test]
fn a_session_the_server_ends_tells_the_phone_to_ask_for_no_notifications_once_and_only_after_it_is_deleted() {
    let mut world = World::new(&signed_in(), |_| Some(error(401, "SESSION_REPLACED")));
    let told = told_the_phone(&mut world);
    assert!(read_access_and_tell(&mut world).is_ok());
    assert_eq!(Sessions::load(&world.store), None);
    assert_eq!(*told.borrow(), [(json!(false), true)]);
    assert!(read_access_and_tell(&mut world).is_ok());
    assert_eq!(told.borrow().len(), 1);
}

#[test]
fn the_phone_hears_nothing_at_a_start_without_a_session_and_hears_each_sign_out_and_sign_in_once() {
    let mut world = World::new(&[], |_| Some(error(404, "NOT_FOUND")));
    let told = told_the_phone(&mut world);
    assert!(read_access_and_tell(&mut world).is_ok());
    assert!(told.borrow().is_empty());
    let session = session_of(&json!({ "accessToken": "a", "refreshToken": "r", "expiresIn": 900 }), 0.0).unwrap();
    world.app.auth.sessions.save(&mut world.store, &session).unwrap();
    let _ = read_access_and_tell(&mut world);
    world.app.auth.sessions.clear(&mut world.store).unwrap();
    let _ = read_access_and_tell(&mut world);
    assert_eq!(*told.borrow(), [(json!(true), true), (json!(false), true)]);
}

fn read_access_and_tell(world: &mut World) -> Result<Access, ApiFailure> {
    access_of_reply(world.run(super::super::startup::AccessAndPhone::default()))
}

fn seat(status: &str, verified: bool) -> Outcome {
    reply(
        200,
        json!({ "data": { "status": status, "source": null, "invitesLeft": 0, "phoneVerified": verified, "joinedAt": null, "admittedAt": null } }),
    )
}

fn old_terms() -> Value {
    let mut old = terms();
    old["termsValid"] = json!(false);
    old
}

fn read_with(agreed: bool, seat: Outcome) -> (Step, AccessKind, Vec<String>) {
    let consents = consent(if agreed { terms() } else { old_terms() });
    let mut world = World::new(
        &with(&[("invite", "INV1")]),
        router(vec![
            ("GET /me/consents", consents),
            ("GET /me/bot-access", seat),
            ("POST /me/bot-access/redeem", access("ADMITTED")),
        ]),
    );
    let read = read_access(&mut world).unwrap();
    (read.step, read.kind, world.paths())
}

#[test]
fn the_phone_comes_before_the_terms_and_nothing_is_redeemed_until_both_are_done() {
    let asked = ["GET /me/consents", "GET /me/bot-access"];
    for (agreed, verified, step) in [(false, false, Step::Contact), (true, false, Step::Contact), (false, true, Step::Terms)] {
        let (got, kind, paths) = read_with(agreed, seat("NONE", verified));
        assert_eq!((got, kind), (step, AccessKind::SignedOut), "{agreed} {verified}");
        assert_eq!(paths, asked, "{agreed} {verified}");
    }
    let (step, kind, paths) = read_with(true, seat("NONE", true));
    assert_eq!((step, kind, paths.len()), (Step::None, AccessKind::Admitted, 3));
}

#[test]
fn terms_come_first_when_the_server_refuses_or_cannot_answer_the_seat_read() {
    for refused in [
        error(403, "TERMS_REQUIRED"),
        error(503, "DOWN"),
        Outcome::Failed {
            kind: exact_runner::FailureKind::Network,
            message: "offline".into(),
        },
    ] {
        assert_eq!(read_with(false, refused).0, Step::Terms);
    }
}

#[test]
fn an_admitted_account_with_old_terms_sees_only_the_terms() {
    assert_eq!(read_with(false, seat("ADMITTED", false)).0, Step::Terms);
}

#[test]
fn a_phone_link_refused_for_the_terms_says_so() {
    let mut world = World::new(&signed_in(), router(vec![("POST /me/contact/phone", error(403, "TERMS_REQUIRED"))]));
    let refused = phone_of(world.run(LinkPhone {
        phone: "+821012345678".into(),
        code: "123456".into(),
    }));
    assert_eq!((refused.ok, refused.kind), (false, "terms"));
    assert!(!refused.message.is_empty());
}

#[test]
fn the_seat_is_read_again_after_the_terms_are_agreed() {
    let agreed = Rc::new(Cell::new(false));
    let now_agreed = agreed.clone();
    let mut world = World::new(&signed_in(), move |request: &Request| {
        Some(match request.url.replace(BASE, "").as_str() {
            "/me/consents" => consent(if now_agreed.get() { terms() } else { old_terms() }),
            "/me/bot-access" => seat(if now_agreed.get() { "ADMITTED" } else { "WAITLISTED" }, true),
            _ => error(404, "NOT_FOUND"),
        })
    });
    assert_eq!(read_access(&mut world).unwrap().step, Step::Terms);
    agreed.set(true);
    assert_eq!(read_access(&mut world).unwrap().kind, AccessKind::Admitted);
    assert_eq!(world.paths().iter().filter(|path| *path == "GET /me/bot-access").count(), 2);
}

#[test]
fn the_taken_number_sentence_shows_only_after_the_code_is_checked() {
    let taken = || error(409, "PHONE_TAKEN");
    let line = "이미 가입한 번호예요. 전에 가입한 방법으로 로그인하거나 다른 번호를 입력해 주세요.";
    let mut sending = World::new(&signed_in(), router(vec![("POST /auth/phone/send", taken())]));
    let sent = phone_of(sending.run(SendCode("+821012345678".into())));
    assert_ne!((sent.kind, sent.message.as_str()), ("taken", line));
    let mut linking = World::new(&signed_in(), router(vec![("POST /me/contact/phone", taken())]));
    let linked = phone_of(linking.run(LinkPhone {
        phone: "+821012345678".into(),
        code: "123456".into(),
    }));
    assert_eq!((linked.kind, linked.message.as_str()), ("taken", line));
    let mut english = World::new(&signed_in(), router(vec![("POST /me/contact/phone", taken())]));
    english.app.set_language("en");
    let linked = phone_of(english.run(LinkPhone {
        phone: "+821012345678".into(),
        code: "123456".into(),
    }));
    assert_eq!(
        linked.message,
        "This number already has an account. Sign in the way you signed up before, or enter another number."
    );
}
