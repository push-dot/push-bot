use exact_runner::{FailureKind, Outcome, Value};
use serde_json::{json, Value as Json};

use crate::app::flow::Need;
use crate::app::outgoing::masked;
use crate::app::steps::{Fetch, Steps};
use crate::app::world::{signed_in, World, NOW};
use crate::features::{chat, materials};
use crate::shared::infra::constants::IDEMPOTENCY_KEY_HEADER;
use crate::shared::infra::http::{Method, Options};
use crate::shared::testing::reply;

const NUMBER: &str = "500101-1234567";
const MASKED: &str = "500101-1******";
const SIXTEEN: &str = "4111111111111111";

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sent {
    Masked,
    NamesOnly,
    LeftOut,
}

fn sent(method: Method, path: &str) -> Sent {
    let body = json!({ "text": NUMBER, "fullName": { "familyName": NUMBER } });
    let options = Options {
        body: Some(body),
        ..Options::default()
    };
    let Need::Api(_, _, options) = masked(Need::Api(method, path.into(), options), NOW) else {
        panic!("an api need");
    };
    let body = options.body.unwrap_or_default();
    match (body["text"] == MASKED, body["fullName"]["familyName"] == MASKED) {
        (true, true) => Sent::Masked,
        (false, true) => Sent::NamesOnly,
        (false, false) => Sent::LeftOut,
        other => panic!("{path} {other:?}"),
    }
}

#[test]
fn each_path_is_masked_or_left_out_as_listed() {
    use Method::{Delete, Patch, Post, Put};
    for (method, path, expected) in [
        (Post, "bots", Sent::Masked),
        (Patch, "bots/b1", Sent::Masked),
        (Post, "bots/link-preview", Sent::Masked),
        (Post, "code/sessions", Sent::Masked),
        (Post, "documents", Sent::Masked),
        (Post, "career-evidence", Sent::Masked),
        (Patch, "me/profile", Sent::Masked),
        (Patch, "me/settings", Sent::Masked),
        (Put, "me/consents", Sent::Masked),
        (Post, "me/links", Sent::Masked),
        (Patch, "me/memories/m1", Sent::Masked),
        (Post, "me/message-reports", Sent::Masked),
        (Post, "me/crash-reports", Sent::Masked),
        (Post, "applications", Sent::Masked),
        (Post, "me/bot-access", Sent::Masked),
        (Post, "me/bot-access/invites", Sent::Masked),
        (Post, "something/new", Sent::Masked),
        (Post, "auth/apple/native", Sent::NamesOnly),
        (Post, "auth/phone/verify", Sent::NamesOnly),
        (Post, "billing/iap/verify", Sent::LeftOut),
        (Post, "vault/secrets", Sent::LeftOut),
        (Post, "vault/secrets/cancel", Sent::LeftOut),
        (Post, "vault/secret-use", Sent::LeftOut),
        (Put, "me/code-keys/anthropic", Sent::LeftOut),
        (Post, "me/devices", Sent::LeftOut),
        (Post, "me/devices/unregister", Sent::LeftOut),
        (Post, "me/contact/phone", Sent::LeftOut),
        (Post, "me/bot-access/redeem", Sent::LeftOut),
        (Delete, "me", Sent::LeftOut),
    ] {
        assert_eq!(sent(method, path), expected, "{path}");
    }
}

fn bodies(fetches: Vec<Fetch>) -> Vec<Json> {
    let mut world = World::new(&signed_in(), |_| Some(reply(200, json!({ "data": {} }))));
    for fetch in fetches {
        world.run(Steps::new(vec![fetch], |_, _, _, _| Ok(Value::str(""))));
    }
    world.calls.iter().map(|call| call.body.clone()).collect()
}

fn post(path: &str, body: Json) -> Fetch {
    Fetch::new(Method::Post, path).body(body)
}

#[test]
fn typed_text_of_each_feature_goes_out_masked() {
    let fetches = vec![
        chat::report_message("m1", "b1", "OTHER", NUMBER),
        post("code/sessions", json!({ "title": NUMBER })),
        Fetch::new(Method::Patch, "me/profile").body(json!({ "intro": NUMBER })),
        materials::post_career_evidence(json!({ "title": NUMBER })),
        Fetch::new(Method::Patch, "me/memories/m1").body(json!({ "content": NUMBER })),
        post("me/links", json!({ "url": format!("https://a.example/?rrn={NUMBER}") })),
        post("applications", json!({ "note": NUMBER })),
        post("documents/d1/versions", json!({ "blocks": [{ "text": NUMBER }] })),
    ];
    let count = fetches.len();
    let sent = bodies(fetches);
    assert_eq!(sent.len(), count);
    for body in sent {
        let text = body.to_string();
        assert!(text.contains("1******") && !text.contains("1234567"), "{text}");
    }
}

#[test]
fn secrets_codes_purchases_and_ids_go_out_unchanged() {
    let password = json!({ "password": SIXTEEN });
    let code = json!({ "phone": "01012345678", "code": SIXTEEN });
    let purchase = json!({ "transactionId": "9410011234567892", "signedTransaction": NUMBER });
    let ids = json!({ "messageId": NUMBER, "idempotencyKey": NUMBER, "nextCursor": NUMBER, "contentBase64": NUMBER, "expectedRevision": 9001011234567_u64 });
    let sent = bodies(vec![
        post("vault/secrets", password.clone()),
        post("auth/phone/verify", code.clone()),
        post("billing/iap/verify", purchase.clone()),
        post("applications", ids.clone()),
    ]);
    assert_eq!(sent, [password, code, purchase, ids]);
}

#[test]
fn a_retry_sends_the_same_bytes_under_the_same_key() {
    let mut answers = vec![
        reply(201, json!({ "data": {} })),
        Outcome::Failed {
            kind: FailureKind::Network,
            message: "lost".into(),
        },
    ];
    let mut world = World::new(&signed_in(), move |_| answers.pop());
    for _ in 0..2 {
        let fetch = post("me/links", json!({ "url": format!("https://a.example/?rrn={NUMBER}") }));
        world.run(Steps::new(vec![fetch], |_, _, _, _| Ok(Value::str(""))));
    }
    let [first, again] = &world.calls[..] else { panic!("two sends") };
    assert_eq!(first.body, again.body);
    let key = |call: &crate::app::world::Call| call.headers.iter().find(|(name, _)| name == IDEMPOTENCY_KEY_HEADER).cloned();
    assert!(key(first).is_some());
    assert_eq!(key(first), key(again));
}

#[test]
fn search_words_and_links_in_an_address_are_masked_and_cursors_are_not() {
    let query = vec![("q".to_string(), NUMBER.to_string()), ("cursor".to_string(), NUMBER.to_string())];
    let options = Options { query, ..Options::default() };
    let Need::Api(_, _, options) = masked(Need::Api(Method::Get, "postings".into(), options), NOW) else {
        panic!("an api need");
    };
    assert_eq!(options.query[0].1, MASKED);
    assert_eq!(options.query[1].1, NUMBER);
}

#[test]
fn a_file_name_in_a_header_is_masked() {
    let options = Options {
        headers: vec![("X-File-Name".to_string(), format!("%EC%9D%B4%EB%A0%A5%EC%84%9C%20{NUMBER}.pdf"))],
        ..Options::default()
    };
    let Need::Api(_, _, options) = masked(Need::Api(Method::Post, "sources".into(), options), NOW) else {
        panic!("an api need");
    };
    assert_eq!(options.headers[0].1, "%EC%9D%B4%EB%A0%A5%EC%84%9C%20500101-1******.pdf");
}
