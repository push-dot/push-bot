use exact_runner::{Answer, DataSource, Dispatch, Outcome, Request, Store, Target};
use serde_json::{json, Value as Json};

use crate::shared::testing::{reply, store};
use crate::{PushBot, RUST_SOURCES};

const NOW: f64 = 1_000_000.0;

fn signed_in() -> Store {
    let mut s = store(&[(
        "session",
        &json!({ "accessToken": "a", "refreshToken": "r", "accessExpiresAt": NOW + 600_000.0 }).to_string(),
    )]);
    s.set_epoch_at_zero(NOW);
    s
}

fn later(answer: Answer) -> Request {
    match answer {
        Answer::Later(request) => request,
        Answer::Now(value) => panic!("expected a request, got {value:?}"),
    }
}

fn now(answer: Answer) -> exact_runner::Value {
    match answer {
        Answer::Now(value) => value,
        Answer::Later(request) => panic!("expected a value, got {request:?}"),
    }
}

fn ok(body: Json) -> Outcome {
    reply(200, json!({ "data": body }))
}

#[test]
fn the_rust_list_names_the_terms_and_every_source() {
    let mut expected = vec!["termsDocument"];
    expected.extend(super::SOURCES);
    expected.push("setTimeOffset");
    expected.extend(crate::features::bots::SOURCES);
    expected.extend(crate::features::me::SOURCES);
    expected.extend(crate::features::billing::SOURCES);
    expected.extend(crate::features::materials::SOURCES);
    expected.extend(crate::features::applications::SOURCES);
    expected.extend(crate::features::files::SOURCES);
    expected.extend(crate::features::a2ui::SOURCES);
    expected.extend(crate::features::chat::SOURCES);
    assert_eq!(RUST_SOURCES, expected.as_slice());
}

#[test]
fn every_source_the_contract_declares_is_answered_from_rust() {
    let types = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../app.contract.d.ts")).expect("bun run types writes app.contract.d.ts");
    let map = types
        .split("interface SourceMap {")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .expect("a SourceMap");
    let declared: Vec<&str> = map.lines().filter_map(|l| l.trim().strip_prefix('"')?.split('"').next()).collect();
    assert!(declared.len() > 100, "{declared:?}");
    let missing: Vec<&&str> = declared.iter().filter(|name| !RUST_SOURCES.contains(name)).collect();
    assert!(missing.is_empty(), "the contract declares sources Rust does not answer: {missing:?}");
}

#[test]
fn access_reads_consents_then_bot_access_and_answers_the_access_shape() {
    let mut bot = PushBot::default();
    let mut s = signed_in();
    let target = Target::Resource(0);
    let first = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    assert!(first.url.ends_with("/me/consents"));
    let terms = json!({ "terms": { "version": "1.0", "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x" } });
    let second = later(bot.parse_for(target, &mut s, "access", &[], ok(terms)).unwrap());
    assert!(second.url.ends_with("/me/bot-access"));
    let value = now(bot.parse_for(target, &mut s, "access", &[], ok(json!({ "status": "ADMITTED" }))).unwrap());
    assert_eq!(
        value,
        crate::shapes::ContractValue::to_value(&crate::shapes::Access {
            kind: crate::shapes::AccessKind::Admitted,
            step: String::new(),
            invite_failed: false
        })
    );
}

#[test]
fn a_boot_with_the_keychain_locked_is_pending_not_an_error_and_resumes_when_it_opens() {
    let mut bot = PushBot::default();
    let mut s = store(&[("exact.unavailable.session", "")]);
    s.set_epoch_at_zero(NOW);
    let target = Target::Resource(0);
    let held = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    let token = held.continuation.expect("a continuation");
    assert_eq!(held.wake_ms, Some(250));
    assert!(matches!(bot.dispatch(token, &s), Dispatch::Held));
    assert!(bot.release(&s).is_empty());
    s.set(
        "session",
        &json!({ "accessToken": "a", "refreshToken": "r", "accessExpiresAt": NOW + 600_000.0 }).to_string(),
    )
    .unwrap();
    s.set_clock_ms(250.0);
    assert!(matches!(bot.release(&s).as_slice(), [(t, Dispatch::Again)] if *t == token));
    let next = later(bot.parse_for(target, &mut s, "access", &[], Dispatch::again_outcome()).unwrap());
    assert!(next.url.ends_with("/me/consents"));
}

#[test]
fn a_failed_read_fails_the_resource_as_a_typescript_throw_would() {
    let mut bot = PushBot::default();
    let mut s = signed_in();
    let target = Target::Resource(0);
    later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    let error = bot
        .parse_for(
            target,
            &mut s,
            "access",
            &[],
            reply(500, json!({ "error": { "code": "X", "message": "down" } })),
        )
        .unwrap_err();
    assert!(
        matches!(error, exact_runner::DataError::Failed(exact_runner::failure::FailureCode::Error, _, ref m) if m == "down"),
        "{error:?}"
    );
}

#[test]
fn a_read_let_go_by_the_runner_cancels_its_task() {
    let mut bot = PushBot::default();
    let mut s = signed_in();
    later(bot.answer_for(Target::Resource(0), &mut s, "access", &[]).unwrap());
    bot.forgotten(&s, &[]);
    assert!(bot.parse_for(Target::Resource(0), &mut s, "access", &[], ok(json!({}))).is_err());
}

#[test]
fn open_link_and_recheck_answer_now_and_a_broken_link_fails() {
    let mut bot = PushBot::default();
    let mut s = signed_in();
    let opened = now(bot
        .answer_for(
            Target::Mutation(0),
            &mut s,
            "openLink",
            &[exact_runner::Value::str("pushbot://invite/abcd1234")],
        )
        .unwrap());
    assert_eq!(opened, crate::shapes::ContractValue::to_value(&crate::shapes::Opened { path: "/".into() }));
    assert_eq!(s.get("invite"), Some("ABCD1234"));
    assert!(bot
        .answer_for(Target::Mutation(0), &mut s, "openLink", &[exact_runner::Value::str("/bots/%zz")])
        .is_err());
    assert_eq!(
        now(bot.answer_for(Target::Mutation(1), &mut s, "recheck", &[]).unwrap()),
        crate::shapes::ContractValue::to_value(&crate::shapes::Done { ok: true })
    );
}

#[test]
fn set_time_offset_answers_done_and_refuses_an_offset_no_zone_has() {
    let mut bot = PushBot::default();
    let mut s = signed_in();
    let set = |bot: &mut PushBot, s: &mut Store, minutes: f64| {
        now(bot
            .answer_for(Target::Mutation(0), s, "setTimeOffset", &[exact_runner::Value::Number(minutes)])
            .unwrap())
    };
    assert_eq!(
        set(&mut bot, &mut s, 60.0),
        crate::shapes::ContractValue::to_value(&crate::shapes::Done { ok: true })
    );
    assert_eq!(
        set(&mut bot, &mut s, 0.5),
        crate::shapes::ContractValue::to_value(&crate::shapes::Done { ok: false })
    );
}

#[test]
fn a_target_asked_again_while_its_first_call_is_out_answers_each_reply_in_turn() {
    let mut bot = PushBot::default();
    let mut s = signed_in();
    let target = Target::Resource(0);
    later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    let terms = json!({ "terms": { "version": "1.0", "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x" } });
    let first = later(bot.parse_for(target, &mut s, "access", &[], ok(terms.clone())).unwrap());
    assert!(first.url.ends_with("/me/bot-access"));
    now(bot.parse_for(target, &mut s, "access", &[], ok(json!({ "status": "ADMITTED" }))).unwrap());
    later(bot.parse_for(target, &mut s, "access", &[], ok(terms)).unwrap());
}

#[test]
fn a_native_runner_that_lets_the_first_call_go_answers_the_second_with_the_reply() {
    let mut bot = PushBot::default();
    let mut s = signed_in();
    let target = Target::Resource(0);
    let first = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    let second = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    assert_ne!(first.fetch, second.fetch);
    let still = exact_runner::InFlight {
        target,
        source: "access",
        args: &[],
        fetch: second.fetch,
        continuation: None,
    };
    bot.forgotten(&s, std::slice::from_ref(&still));
    let terms = json!({ "terms": { "version": "1.0", "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x" } });
    let next = bot.parse_fetch_for(target, second.fetch, &mut s, "access", &[], ok(terms)).unwrap();
    let Some(Answer::Later(next)) = next else { panic!("the second call asks on") };
    assert!(next.url.ends_with("/me/bot-access"));
    let done = bot
        .parse_fetch_for(target, next.fetch, &mut s, "access", &[], ok(json!({ "status": "ADMITTED" })))
        .unwrap();
    assert!(matches!(done, Some(Answer::Now(_))));
    assert!(bot.parse_for(target, &mut s, "access", &[], ok(json!({}))).is_err());
}

#[test]
fn the_native_runner_calls_forgotten_once_per_let_go_and_the_newer_call_still_takes_its_reply_by_fetch() {
    let mut bot = PushBot::default();
    let mut s = signed_in();
    let target = Target::Resource(0);
    let first = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    let second = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    let still = exact_runner::InFlight {
        target,
        source: "access",
        args: &[],
        fetch: second.fetch,
        continuation: None,
    };
    bot.forgotten(&s, std::slice::from_ref(&still));
    let terms = json!({ "terms": { "version": "1.0", "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x" } });
    let Some(Answer::Later(next)) = bot.parse_fetch_for(target, second.fetch, &mut s, "access", &[], ok(terms)).unwrap() else {
        panic!("the newer call asks on")
    };
    assert_ne!(next.fetch, first.fetch);
    assert!(next.url.ends_with("/me/bot-access"));
}
