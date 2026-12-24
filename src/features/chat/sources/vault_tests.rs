use exact_runner::{Outcome, Value};
use serde_json::json;

use super::{shape, start};
use crate::app::runtime::Start;
use crate::app::world::{signed_in, World, BASE};
use crate::features::chat::{ChatAction, ChatItem, VaultCard};
use crate::shapes::{self, ContractValue};
use crate::shared::testing::reply;
use crate::shared::utils::catalog::catalog_text;

const SECRET: &str = "hunter2-very-secret";

fn world(route: impl Fn(&str, &str) -> Outcome + 'static) -> World {
    World::new(&signed_in(), move |r| Some(route(&r.method, &r.url.replace(BASE, ""))))
}

fn s(v: &str) -> Value {
    Value::str(v)
}

fn card(request_id: &str, flow: &str, kind: &str, label: &str) -> VaultCard {
    VaultCard {
        id: format!("vault-{request_id}"),
        request_id: request_id.into(),
        flow: flow.into(),
        kind: kind.into(),
        label: label.into(),
        site_name: "사람인".into(),
        site_domain: "saramin.co.kr".into(),
        mode: "persistent".into(),
        status: "pending".into(),
        ..VaultCard::default()
    }
}

fn seed(w: &mut World, cards: Vec<VaultCard>) {
    w.app.chat().sessions.of("b1").dispatch(&ChatAction::Vault(cards));
}

fn status_of(w: &mut World, request_id: &str) -> String {
    w.app
        .chat()
        .sessions
        .of("b1")
        .state
        .items
        .iter()
        .find_map(|i| match i {
            ChatItem::Vault(c) if c.request_id == request_id => Some(c.status.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

fn ask<T: ContractValue>(w: &mut World, source: &str, args: &[Value]) -> T {
    let value = match start(&mut w.app, &mut w.store, source, args).expect("a vault source").expect("started") {
        Start::Now(value) => value,
        Start::Flow(flow) => {
            let id = w.spawn_boxed(flow);
            w.settle();
            shape(w.done.remove(&id).expect("the flow finished")).expect("an answer")
        }
    };
    T::from_value(&value).expect("the source's shape")
}

fn submit(w: &mut World, request: &str) -> shapes::VaultSubmit {
    ask(w, "chatVaultSubmit", &[s("b1"), s(request), s("me@x.kr"), s(SECRET), s(""), s("")])
}

fn saved() -> Outcome {
    reply(201, json!({ "data": { "secretRef": "sec-1", "status": "saved" } }))
}

fn failing(status: u16, code: &str) -> Outcome {
    reply(status, json!({ "error": { "code": code, "message": code } }))
}

fn everything_kept(w: &mut World) -> String {
    let view = w.app.chat().sessions.of("b1").view("ko", 0.0, "");
    format!("{:?} {:?}", w.app.chat().sessions.of("b1").state, view.to_value())
}

#[test]
fn a_login_goes_to_the_vault_once_and_no_chat_state_keeps_the_value() {
    let mut w = world(|m, p| {
        if m == "POST" && p == "/vault/secrets" {
            saved()
        } else {
            failing(404, "NOT_FOUND")
        }
    });
    seed(&mut w, vec![card("r1", "secureInput", "login", "사람인 로그인")]);
    let out = submit(&mut w, "r1");
    assert!(out.ok && !out.refused);
    assert_eq!(status_of(&mut w, "r1"), "done");
    let posts: Vec<_> = w.calls.iter().filter(|c| c.path == "/vault/secrets").collect();
    assert_eq!(posts.len(), 1);
    assert_eq!(
        posts[0].body,
        json!({ "requestId": "r1", "kind": "login", "site": { "domain": "saramin.co.kr" }, "mode": "persistent", "fields": { "username": "me@x.kr", "password": SECRET } })
    );
    assert!(posts[0].headers.iter().all(|(n, _)| !n.eq_ignore_ascii_case("idempotency-key")));
    let kept = everything_kept(&mut w);
    assert!(!kept.contains(SECRET) && !kept.contains("me@x.kr"));
}

#[test]
fn identity_documents_are_refused_and_send_nothing() {
    let mut w = world(|_, _| saved());
    let mut passport = card("r2", "secureInput", "secret", "여권번호");
    passport.identity = true;
    seed(
        &mut w,
        vec![
            passport,
            card("r3", "secureInput", "secret", "운전면허번호"),
            card("r4", "secureInput", "secret", "외국인등록번호"),
            card("r5", "secureInput", "secret", "API 키"),
        ],
    );
    for id in ["r2", "r3", "r4"] {
        assert!(!submit(&mut w, id).ok);
        let view: shapes::VaultRequest = ask(&mut w, "chatVaultRequest", &[s("b1"), s(id)]);
        assert!(view.refused && view.found);
        assert_eq!(
            catalog_text("ko", "vault.note.identityRefusedBody", &[]),
            "여권, 운전면허, 외국인등록번호는 받지 않아요. 여기에 입력하지 마세요."
        );
    }
    assert!(w.calls.is_empty());
    assert!(submit(&mut w, "r5").ok);
    let body = &w.calls[0].body;
    assert!(body.get("identityConsent").is_none());
}

#[test]
fn a_value_the_server_refuses_keeps_the_card_pending_and_says_so() {
    let mut w = world(|_, _| failing(400, "SECRET_KIND_REFUSED"));
    seed(&mut w, vec![card("r1", "secureInput", "secret", "메모")]);
    let out = submit(&mut w, "r1");
    assert!(!out.ok && out.refused);
    assert_eq!(out.error, "주민등록번호와 카드 번호는 받지 않아요. 여기에 입력하지 마세요.");
    assert_eq!(status_of(&mut w, "r1"), "pending");
    assert!(!everything_kept(&mut w).contains(SECRET));
}

#[test]
fn an_expired_request_closes_the_card() {
    let mut w = world(|_, _| failing(410, "REQUEST_EXPIRED"));
    seed(&mut w, vec![card("r1", "secureInput", "login", "로그인")]);
    let out = submit(&mut w, "r1");
    assert!(!out.ok);
    assert_eq!(out.error, "요청 시간이 지났어요");
    assert_eq!(status_of(&mut w, "r1"), "expired");
}

#[test]
fn a_card_for_a_resident_number_or_a_card_number_sends_nothing() {
    let mut w = world(|_, _| saved());
    seed(
        &mut w,
        vec![
            card("r1", "secureInput", "secret", "주민등록번호"),
            card("r2", "secureInput", "secret", "카드 번호"),
        ],
    );
    assert!(!submit(&mut w, "r1").ok);
    assert!(!submit(&mut w, "r2").ok);
    assert!(w.calls.is_empty());
    let view: shapes::VaultRequest = ask(&mut w, "chatVaultRequest", &[s("b1"), s("r1")]);
    assert!(view.refused && view.found);
}

#[test]
fn cancel_and_secret_use_answer_the_server_and_set_the_status() {
    let mut w = world(|_, _| reply(200, json!({ "data": {} })));
    seed(
        &mut w,
        vec![
            card("c1", "secureInput", "login", "로그인"),
            card("u1", "secretUse", "", "사람인 로그인"),
            card("u2", "secretUse", "", "사람인 로그인"),
        ],
    );
    assert!(ask::<shapes::VaultReply>(&mut w, "chatVaultCancel", &[s("b1"), s("c1")]).ok);
    assert!(ask::<shapes::VaultReply>(&mut w, "chatVaultUse", &[s("b1"), s("u1"), Value::Bool(true)]).ok);
    assert!(ask::<shapes::VaultReply>(&mut w, "chatVaultUse", &[s("b1"), s("u2"), Value::Bool(false)]).ok);
    assert_eq!(["c1", "u1", "u2"].map(|id| status_of(&mut w, id)), ["canceled", "approved", "denied"]);
    let bodies: Vec<_> = w.calls.iter().map(|c| (c.path.clone(), c.body.clone())).collect();
    assert_eq!(bodies[0], ("/vault/secrets/cancel".into(), json!({ "requestId": "c1" })));
    assert_eq!(bodies[1], ("/vault/secret-use".into(), json!({ "requestId": "u1", "approved": true })));
    assert_eq!(bodies[2].1, json!({ "requestId": "u2", "approved": false }));
}

#[test]
fn open_requests_come_back_as_cards_after_a_reload() {
    let mut w = world(|_, p| {
        if p.starts_with("/vault/requests") {
            reply(
                200,
                json!({ "data": { "items": [
                    { "type": "request_secure_input", "requestId": "r9", "kind": "otp", "label": "인증 코드", "site": { "domain": "a.kr", "name": "A" }, "mode": "ephemeral", "identity": false, "status": "pending" }
                ] } }),
            )
        } else {
            failing(404, "NOT_FOUND")
        }
    });
    assert!(ask::<shapes::VaultReply>(&mut w, "chatVaultPending", &[s("b1"), s("e")]).ok);
    assert_eq!(status_of(&mut w, "r9"), "pending".to_string());
    assert_eq!(w.calls[0].path, "/vault/requests?status=pending");
    assert!(!w.app.chat().sessions.of("b1").view("ko", 0.0, "").running);
}

#[test]
fn pending_cards_only_land_in_their_own_bot_thread() {
    let mut w = world(|_, p| {
        if p.starts_with("/vault/requests") {
            reply(
                200,
                json!({ "data": { "items": [
                    { "type": "request_secure_input", "requestId": "r9", "kind": "otp", "label": "인증 코드", "site": null, "mode": "ephemeral", "identity": false, "status": "pending", "botId": "mock-vault" }
                ] } }),
            )
        } else {
            failing(404, "NOT_FOUND")
        }
    });
    let other = ask::<shapes::VaultReply>(&mut w, "chatVaultPending", &[s("b1"), s("e")]);
    assert!(!other.ok);
    assert!(w.app.chat().sessions.of("b1").state.items.is_empty());
    let own = ask::<shapes::VaultReply>(&mut w, "chatVaultPending", &[s("mock-vault"), s("e")]);
    assert!(own.ok);
    assert!(w
        .app
        .chat()
        .sessions
        .of("mock-vault")
        .state
        .items
        .iter()
        .any(|item| matches!(item, ChatItem::Vault(card) if card.request_id == "r9")));
}

#[test]
fn a_request_missing_from_the_session_is_fetched_from_pending() {
    let mut w = world(|_, p| {
        if p.starts_with("/vault/requests") {
            reply(
                200,
                json!({ "data": { "items": [
                    { "type": "request_secure_input", "requestId": "r9", "kind": "login", "label": "사람인 로그인", "site": { "domain": "saramin.co.kr", "name": "사람인" }, "mode": "persistent", "identity": false, "status": "pending" }
                ] } }),
            )
        } else {
            failing(404, "NOT_FOUND")
        }
    });
    let view: shapes::VaultRequest = ask(&mut w, "chatVaultFetchRequest", &[s("b1"), s("r9")]);
    assert!(view.found && !view.missing);
    assert_eq!(view.title, "로그인 정보");
    assert_eq!(view.site, "사람인 · saramin.co.kr");
}

#[test]
fn a_request_that_is_not_pending_is_missing_not_loading() {
    let mut w = world(|_, _| reply(200, json!({ "data": { "items": [] } })));
    let view: shapes::VaultRequest = ask(&mut w, "chatVaultFetchRequest", &[s("b1"), s("nope")]);
    assert!(!view.found && view.missing);
}

#[test]
fn a_request_not_checked_yet_stays_loading() {
    let mut w = world(|_, _| reply(200, json!({ "data": { "items": [] } })));
    let view: shapes::VaultRequest = ask(&mut w, "chatVaultRequest", &[s("b1"), s("nope")]);
    assert!(!view.found && !view.missing);
}

#[test]
fn a_pending_card_missing_from_a_successful_pending_list_is_expired() {
    let mut w = world(|_, p| {
        if p.starts_with("/vault/requests") {
            reply(200, json!({ "data": { "items": [] } }))
        } else {
            failing(404, "NOT_FOUND")
        }
    });
    seed(&mut w, vec![card("r1", "secureInput", "login", "로그인")]);
    w.app.chat().sessions.of("b1").known.insert("vault-r1".into());
    let out = ask::<shapes::VaultReply>(&mut w, "chatVaultPending", &[s("b1"), s("e")]);
    assert!(!out.ok);
    assert_eq!(status_of(&mut w, "r1"), "expired");
}

#[test]
fn a_card_that_arrived_after_the_chat_opened_is_not_expired_by_an_empty_pending_list() {
    let mut w = world(|_, p| {
        if p.starts_with("/vault/requests") {
            reply(200, json!({ "data": { "items": [] } }))
        } else {
            failing(404, "NOT_FOUND")
        }
    });
    seed(&mut w, vec![card("r1", "secureInput", "login", "로그인")]);
    ask::<shapes::VaultReply>(&mut w, "chatVaultPending", &[s("b1"), s("e")]);
    assert_eq!(status_of(&mut w, "r1"), "pending");
}

#[test]
fn a_failed_pending_list_leaves_the_card_pending() {
    let mut w = world(|_, _| failing(500, "INTERNAL"));
    seed(&mut w, vec![card("r1", "secureInput", "login", "로그인")]);
    ask::<shapes::VaultReply>(&mut w, "chatVaultPending", &[s("b1"), s("e")]);
    assert_eq!(status_of(&mut w, "r1"), "pending");
}

fn later(w: &mut World, source: &str, args: &[Value]) -> u64 {
    let Start::Flow(flow) = start(&mut w.app, &mut w.store, source, args).expect("a vault source").expect("started") else {
        panic!("{source} is a flow")
    };
    let id = w.spawn_boxed(flow);
    w.settle();
    id
}

#[test]
fn a_pending_list_asked_before_a_card_arrived_leaves_the_card_pending() {
    let mut w = world(|_, _| reply(200, json!({ "data": { "items": [] } })));
    w.hold = Box::new(|_| true);
    let read = later(&mut w, "chatVaultPending", &[s("b1")]);
    assert!(!w.done.contains_key(&read));
    seed(&mut w, vec![card("r9", "secureInput", "secret", "메모")]);
    w.hold = Box::new(|_| false);
    w.settle();
    assert!(w.done.contains_key(&read));
    assert_eq!(status_of(&mut w, "r9"), "pending");
}
