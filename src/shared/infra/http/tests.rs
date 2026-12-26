use exact_runner::{FailureKind, Outcome, Request, Response};
use serde_json::{json, Value};

use super::*;
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::testing::{body_of, header, offline, reply};

const BASE: &str = "https://api.test/api/v1";

fn bearer(token: &str) -> String {
    format!("Bearer {token}")
}

fn keys() -> impl FnMut() -> String {
    let mut n = 0;
    move || {
        n += 1;
        format!("key-{n}")
    }
}

fn drive_full(
    mut exchange: Exchange,
    token: Option<&str>,
    mut server: impl FnMut(&Request) -> Outcome,
    renew: Option<&str>,
) -> (Result<Response, ApiFailure>, Vec<Request>, Vec<u64>) {
    let mut sent = vec![];
    let mut waits = vec![];
    let mut auth = token;
    let mut step = Step::Send(exchange.send(BASE, auth));
    loop {
        step = match step {
            Step::Send(request) => {
                let outcome = server(&request);
                sent.push(request);
                exchange.landed(outcome)
            }
            Step::Refresh(_) => {
                auth = renew;
                exchange.refreshed(BASE, renew.is_some(), renew)
            }
            Step::Wait(ms) => {
                waits.push(ms);
                Step::Send(exchange.send(BASE, auth))
            }
            Step::Done(result) => return (result, sent, waits),
        }
    }
}

fn drive(
    exchange: Exchange,
    token: Option<&str>,
    server: impl FnMut(&Request) -> Outcome,
    renew: Option<&str>,
) -> (Result<Response, ApiFailure>, Vec<Request>) {
    let (result, sent, _) = drive_full(exchange, token, server, renew);
    (result, sent)
}

fn get(path: &str, token: Option<&str>, server: impl FnMut(&Request) -> Outcome) -> Result<Response, ApiFailure> {
    drive(Exchange::new(Method::Get, path, Options::default(), keys()), token, server, None).0
}

fn reply_with_headers(status: u16, body: Value, headers: Vec<(&str, &str)>) -> Outcome {
    Outcome::Response(Response {
        status,
        headers: headers.into_iter().map(|(n, v)| (n.to_string(), v.to_string())).collect(),
        body: body.to_string().into_bytes(),
    })
}

fn rate_limited(headers: Vec<(&str, &str)>) -> Outcome {
    reply_with_headers(
        429,
        json!({ "error": { "code": "RATE_LIMITED", "message": "slow down", "userMessage": "잠시 후 다시 시도해 주세요." } }),
        headers,
    )
}

fn expired() -> Outcome {
    reply(401, json!({ "error": { "code": "UNAUTHORIZED", "message": "expired" } }))
}

fn renewing(request: &Request) -> Outcome {
    if header(request, "Authorization") == Some(&bearer("new")) {
        reply(200, json!({ "data": "ok" }))
    } else {
        expired()
    }
}

#[test]
fn sends_json_with_the_stored_bearer_token_and_the_query() {
    let options = Options {
        body: Some(json!({ "postingId": "p1" })),
        query: vec![("q".into(), "push".into()), ("cursor".into(), String::new())],
        ..Options::default()
    };
    let (_, sent) = drive(
        Exchange::new(Method::Post, "bots", options, keys()),
        Some("old"),
        |_| reply(200, json!({ "data": [] })),
        None,
    );
    assert_eq!((sent[0].method.as_str(), sent[0].url.as_str()), ("POST", "https://api.test/api/v1/bots?q=push"));
    assert_eq!(
        sent[0].headers,
        [
            ("Accept", "application/json"),
            ("X-Client-App", "push-bot"),
            ("X-Client-Version", "1.0.0"),
            ("Accept-Language", "ko"),
            ("Content-Type", "application/json"),
            ("Authorization", "Bearer old"),
            ("Idempotency-Key", "key-1"),
        ]
        .map(|(n, v)| (n.to_string(), v.to_string()))
    );
    assert_eq!(body_of(&sent[0]), json!({ "postingId": "p1" }));
}

#[test]
fn a_query_is_form_encoded_and_slashes_join_once() {
    let query = [("q".to_string(), "a b&c/한".to_string())];
    assert_eq!(
        url_of("https://api.test/api/v1//", "/bots", &query),
        "https://api.test/api/v1/bots?q=a+b%26c%2F%ED%95%9C"
    );
    assert_eq!(url_of(BASE, "bots", &[]), "https://api.test/api/v1/bots");
}

#[test]
fn a_401_asks_for_a_refresh_once_and_retries_with_the_new_token() {
    let mut exchange = Exchange::new(Method::Get, "bots", Options::default(), keys());
    exchange.send(BASE, Some("old"));
    assert_eq!(exchange.landed(expired()), Step::Refresh("old".into()));
    let (result, sent) = drive(
        Exchange::new(Method::Get, "bots", Options::default(), keys()),
        Some("old"),
        renewing,
        Some("new"),
    );
    assert_eq!(data(&result.unwrap()), Ok(Some(json!("ok"))));
    let auth: Vec<_> = sent.iter().map(|r| header(r, "Authorization").map(str::to_string)).collect();
    assert_eq!(auth, [Some(bearer("old")), Some(bearer("new"))]);
}

#[test]
fn an_authenticated_retry_aborts_instead_of_sending_without_a_bearer_after_the_session_is_gone() {
    let mut exchange = Exchange::new(Method::Get, "me/bot-access", Options::default(), keys());
    exchange.send(BASE, Some("old"));
    assert!(matches!(exchange.landed(expired()), Step::Refresh(_)));
    assert!(matches!(
        exchange.refreshed(BASE, false, None),
        Step::Done(Err(ApiFailure {
            kind: crate::shared::api::errors::ErrorKind::Unauthorized,
            ..
        }))
    ));
    let step = exchange.refreshed(BASE, false, None);
    assert!(matches!(
        step,
        Step::Done(Err(ApiFailure {
            kind: crate::shared::api::errors::ErrorKind::Unauthorized,
            ..
        }))
    ));
    assert!(!matches!(step, Step::Send(_)));
}

#[test]
fn a_refresh_that_renews_nothing_fails_as_the_401_it_answered() {
    let (result, sent) = drive(Exchange::new(Method::Get, "bots", Options::default(), keys()), Some("old"), |_| expired(), None);
    let failure = result.unwrap_err();
    assert_eq!(
        (failure.kind.as_str(), failure.code.as_str(), failure.message.as_str()),
        ("unauthorized", "UNAUTHORIZED", "expired")
    );
    assert_eq!(sent.len(), 1);
}

#[test]
fn a_second_401_after_the_retry_is_not_refreshed_again() {
    let (result, sent) = drive(
        Exchange::new(Method::Get, "bots", Options::default(), keys()),
        Some("old"),
        |_| expired(),
        Some("new"),
    );
    assert_eq!(result.unwrap_err().kind.as_str(), "unauthorized");
    assert_eq!(sent.len(), 2);
}

#[test]
fn the_error_envelope_becomes_a_domain_error_and_the_network_becomes_kind_network() {
    let conflict = reply(
        409,
        json!({ "error": { "code": "REVISION_CONFLICT", "message": "stale", "details": { "revision": 4 } } }),
    );
    let options = Options {
        body: Some(json!({})),
        ..Options::default()
    };
    let (result, _) = drive(
        Exchange::new(Method::Patch, "bots/b1", options, keys()),
        Some("old"),
        move |_| conflict.clone(),
        None,
    );
    assert_eq!(
        result.unwrap_err(),
        ApiFailure {
            kind: crate::shared::api::errors::ErrorKind::Conflict,
            status: 409,
            code: "REVISION_CONFLICT".into(),
            message: "stale".into(),
            user_message: None,
            details: json!({ "revision": 4 }).as_object().cloned(),
        }
    );
    let failure = get("bots", Some("old"), |_| offline("offline")).unwrap_err();
    assert_eq!((failure.kind.as_str(), failure.status, failure.message.as_str()), ("network", 0, "offline"));
}

#[test]
fn an_aborted_fetch_is_not_reported_as_a_network_failure() {
    let failure = get("bots", None, |_| Outcome::Failed {
        kind: FailureKind::Aborted,
        message: "the app aborted the fetch".into(),
    })
    .unwrap_err();
    assert_eq!(failure.code.as_str(), "ABORTED");
    assert!(failure.message.is_empty());
}

#[test]
fn a_body_that_is_not_json_falls_back_to_request_failed() {
    let failure = get("bots", None, |_| {
        Outcome::Response(Response {
            status: 502,
            headers: vec![],
            body: b"<html>".to_vec(),
        })
    })
    .unwrap_err();
    assert_eq!(
        (failure.kind.as_str(), failure.code.as_str(), failure.message.as_str()),
        ("server", "HTTP_ERROR", "request failed")
    );
}

#[test]
fn signed_out_sends_no_authorization_and_a_401_is_not_refreshed() {
    let (result, sent) = drive(
        Exchange::new(Method::Delete, "bots/b1", Options::default(), keys()),
        None,
        |_| reply(204, Value::Null),
        None,
    );
    assert_eq!(data(&result.unwrap()), Ok(None));
    assert_eq!(header(&sent[0], "Authorization"), None);
    assert!(sent[0].body.is_empty());
    let (result, sent) = drive(Exchange::new(Method::Get, "bots", Options::default(), keys()), None, |_| expired(), Some("new"));
    assert_eq!(result.unwrap_err().status, 401);
    assert_eq!(sent.len(), 1);
}

#[test]
fn verbs_answer_the_data_inside_the_envelope_and_envelope_keeps_the_whole_body() {
    let paged = json!({ "data": [{ "id": "b1" }], "limit": { "max": 3 } });
    let ok = get("bots", None, |_| reply(200, paged.clone())).unwrap();
    assert_eq!(data(&ok), Ok(Some(json!([{ "id": "b1" }]))));
    assert_eq!(envelope(&ok), Ok(paged.clone()));
    let bare = get("search", None, |_| reply(200, json!({ "bots": [] }))).unwrap();
    assert_eq!(data(&bare).unwrap_err().code, "INVALID_RESPONSE");
    assert_eq!(
        with_status(&get("a", None, |_| reply(202, json!({ "data": 1 }))).unwrap()),
        Ok((202, Some(json!(1))))
    );
}

#[test]
fn a_204_answers_nothing_from_every_verb_and_is_an_error_for_envelope() {
    let empty = get("bots", None, |_| reply(204, Value::Null)).unwrap();
    assert_eq!(data(&empty), Ok(None));
    let failure = envelope(&empty).unwrap_err();
    assert_eq!((failure.code.as_str(), failure.status), ("INVALID_RESPONSE", 204));
}

#[test]
fn every_post_but_a_stream_carries_a_new_idempotency_key_and_other_verbs_carry_none() {
    let mut key = keys();
    let calls = [
        (Method::Post, "bots"),
        (Method::Post, "me/consents"),
        (Method::Post, "bots/b1/messages/stream"),
        (Method::Get, "bots"),
        (Method::Patch, "bots/b1"),
        (Method::Put, "me/consents"),
        (Method::Delete, "bots/b1"),
    ];
    let keyed: Vec<Option<String>> = calls
        .iter()
        .map(|(method, path)| {
            let request = Exchange::new(*method, path, Options::default(), &mut key).send(BASE, Some("t"));
            header(&request, "Idempotency-Key").map(str::to_string)
        })
        .collect();
    assert_eq!(keyed, [Some("key-1".into()), Some("key-2".into()), None, None, None, None, None]);
}

#[test]
fn the_retry_after_a_401_resends_the_same_idempotency_key_with_the_new_token() {
    let (_, sent) = drive(
        Exchange::new(Method::Post, "bots", Options::default(), keys()),
        Some("old"),
        renewing,
        Some("new"),
    );
    let seen: Vec<_> = sent
        .iter()
        .map(|r| {
            (
                header(r, "Authorization").unwrap().to_string(),
                header(r, "Idempotency-Key").unwrap().to_string(),
            )
        })
        .collect();
    assert_eq!(seen, [(bearer("old"), "key-1".into()), (bearer("new"), "key-1".into())]);
}

#[test]
fn a_callers_own_headers_win_and_raw_bytes_or_an_app_file_go_as_they_are() {
    let options = Options {
        headers: vec![
            ("Idempotency-Key".into(), "mine".into()),
            ("Content-Type".into(), "multipart/form-data; boundary=b".into()),
        ],
        bytes: Some(vec![1, 2]),
        body_to: Some("app:/cache/share/a".into()),
        ..Options::default()
    };
    let request = Exchange::new(Method::Post, "sources", options, keys()).send(BASE, None);
    assert_eq!(header(&request, "Idempotency-Key"), Some("mine"));
    assert_eq!(header(&request, "Content-Type"), Some("multipart/form-data; boundary=b"));
    assert_eq!(
        (request.body.as_slice(), request.body_to.as_deref()),
        (&[1u8, 2][..], Some("app:/cache/share/a"))
    );
    let from = Options {
        body_from: Some("app:/tmp/upload/a".into()),
        ..Options::default()
    };
    let request = Exchange::new(Method::Put, "uploads/1", from, keys()).send(BASE, None);
    assert_eq!((request.body_from.as_deref(), request.body.is_empty()), (Some("app:/tmp/upload/a"), true));
}

#[test]
fn a_required_403_is_classified_by_its_code_before_the_status() {
    let consent = checked(Response {
        status: 403,
        headers: vec![],
        body: json!({ "error": { "code": "CONSENT_REQUIRED" } }).to_string().into_bytes(),
    })
    .unwrap_err();
    assert!(consent.is_consent_required());
    assert!(!consent.is_terms_required());
    let terms = checked(Response {
        status: 403,
        headers: vec![],
        body: json!({ "error": { "code": "TERMS_REQUIRED" } }).to_string().into_bytes(),
    })
    .unwrap_err();
    assert!(terms.is_terms_required());
    let other = checked(Response {
        status: 403,
        headers: vec![],
        body: json!({ "error": { "code": "OTHER" } }).to_string().into_bytes(),
    })
    .unwrap_err();
    assert_eq!(other.kind, ErrorKind::Forbidden);
}

#[test]
fn the_base_url_is_the_origin_and_the_api_path() {
    assert_eq!(base_url("https://api.test"), BASE);
}

#[test]
fn an_empty_token_is_signed_out_so_it_sends_no_authorization_and_a_401_is_not_refreshed() {
    let (result, sent) = drive(
        Exchange::new(Method::Get, "bots", Options::default(), keys()),
        Some(""),
        |_| expired(),
        Some("new"),
    );
    assert_eq!(header(&sent[0], "Authorization"), None);
    assert_eq!((result.unwrap_err().status, sent.len()), (401, 1));
}

#[test]
fn a_request_key_is_a_uuid_v4_that_differs_per_draw_and_per_sign_in() {
    let s = crate::shared::testing::store(&[("session", "one")]);
    let other = crate::shared::testing::store(&[("session", "two")]);
    let first = request_key(&s, 1);
    assert_eq!((first.len(), &first[14..15]), (36, "4"));
    assert_ne!(first, request_key(&s, 2));
    assert_ne!(first, request_key(&other, 1));
}

#[test]
fn a_get_waits_out_retry_after_and_retries_twice_before_the_last_failure() {
    let (result, sent, waits) = drive_full(
        Exchange::new(Method::Get, "bots", Options::default(), keys()),
        Some("t"),
        |_| rate_limited(vec![("Retry-After", "2")]),
        None,
    );
    assert_eq!(sent.len(), 3);
    assert_eq!(waits, [2000, 2000]);
    assert_eq!(result.unwrap_err().message, "잠시 후 다시 시도해 주세요.");
}

#[test]
fn a_retry_after_over_ten_seconds_or_an_http_date_is_not_waited_out() {
    for header in ["30", "Wed, 21 Oct 2015 07:28:00 GMT"] {
        let (result, sent, waits) = drive_full(
            Exchange::new(Method::Get, "bots", Options::default(), keys()),
            Some("t"),
            |_| rate_limited(vec![("Retry-After", header)]),
            None,
        );
        assert_eq!(sent.len(), 1, "{header}");
        assert!(waits.is_empty(), "{header}");
        assert_eq!(result.unwrap_err().message, "잠시 후 다시 시도해 주세요.");
    }
}

#[test]
fn a_503_is_retried_only_with_retry_after_and_writes_are_never_retried() {
    let (_, sent, waits) = drive_full(
        Exchange::new(Method::Get, "bots", Options::default(), keys()),
        Some("t"),
        |_| reply_with_headers(503, json!({ "error": { "code": "UNAVAILABLE", "message": "down" } }), vec![]),
        None,
    );
    assert_eq!((sent.len(), waits.len()), (1, 0));

    let (_, sent, waits) = drive_full(
        Exchange::new(Method::Get, "bots", Options::default(), keys()),
        Some("t"),
        |_| {
            reply_with_headers(
                503,
                json!({ "error": { "code": "UNAVAILABLE", "message": "down" } }),
                vec![("Retry-After", "1")],
            )
        },
        None,
    );
    assert_eq!((sent.len(), waits), (3, vec![1000, 1000]));

    let (_, sent, waits) = drive_full(
        Exchange::new(Method::Post, "bots", Options::default(), keys()),
        Some("t"),
        |_| rate_limited(vec![("Retry-After", "1")]),
        None,
    );
    assert_eq!((sent.len(), waits.len()), (1, 0));
}

#[test]
fn a_final_429_without_a_user_message_uses_the_app_words_not_the_body() {
    let (result, _, _) = drive_full(
        Exchange::new(Method::Get, "bots", Options::default(), keys()),
        Some("t"),
        |_| {
            reply_with_headers(
                429,
                json!({ "error": { "code": "RATE_LIMITED", "message": "developer only" } }),
                vec![("Retry-After", "1")],
            )
        },
        None,
    );
    let failure = result.unwrap_err();
    assert_eq!(failure.message, "request failed");
    assert!(!failure.message.contains("developer only"));
}

#[test]
fn a_plain_read_gives_up_after_twenty_seconds_and_a_write_an_upload_and_a_download_to_a_file_do_not() {
    let limit = |method, options| Exchange::new(method, "documents", options, keys()).send(BASE, Some("t")).timeout_ms;
    assert_eq!(limit(Method::Get, Options::default()), Some(20_000));
    for method in [Method::Post, Method::Put, Method::Patch, Method::Delete] {
        assert_eq!(limit(method, Options::default()), None);
    }
    let upload = Options {
        body_from: Some("app:/tmp/picked/a.pdf".into()),
        ..Options::default()
    };
    assert_eq!(limit(Method::Post, upload), None);
    let download = Options {
        body_to: Some("app:/tmp/a.pdf".into()),
        ..Options::default()
    };
    assert_eq!(limit(Method::Get, download), None);
    let own = Options {
        timeout_ms: Some(8_000),
        ..Options::default()
    };
    assert_eq!(limit(Method::Get, own), Some(8_000));
}

#[test]
fn a_read_whose_answer_holds_long_content_gets_sixty_seconds() {
    let limit = |path: &str| Exchange::new(Method::Get, path, Options::default(), keys()).send(BASE, Some("t")).timeout_ms;
    assert_eq!(limit("code/sessions/s1"), Some(60_000));
    assert_eq!(limit("bots/b1/transcript"), Some(60_000));
    assert_eq!(limit("code/sessions"), Some(20_000));
    assert_eq!(limit("bots/b1"), Some(20_000));
    assert_eq!(limit("me/profile"), Some(20_000));
}
