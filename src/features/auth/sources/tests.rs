use crate::app::world::{folder_op, keep_folders};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use exact_runner::{Answer, DataSource, Dispatch, FailureKind, Outcome, Request, Store, Target};
use serde_json::{json, Value as Json};

use crate::app::world::World;
use crate::features::auth::SignOut;
use crate::shapes::{self, ContractValue};
use crate::shared::infra::constants::PUSH_TOKEN_SECRET;
use crate::shared::infra::expo::{self, Expo};
use crate::shared::infra::secret::Sessions;
use crate::shared::testing::{body_of, reply, store};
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

#[derive(Default)]
struct Files(BTreeMap<String, Vec<u8>>, std::collections::BTreeSet<String>);

impl Files {
    fn answer(&mut self, request: &Request) -> Outcome {
        let op: Json = serde_json::from_slice(request.storage.as_deref().unwrap_or_default()).unwrap_or_default();
        let path = op["args"]["path"].as_str().unwrap_or_default().to_string();
        keep_folders(&mut self.1, self.0.keys());
        if let Some(refused) = folder_op(&mut self.1, &op) {
            return Outcome::Storage(refused.to_string().into_bytes());
        }
        let reply = match op["op"].as_str() {
            Some("fs.readFile") => match self.0.get(&path) {
                Some(bytes) => json!({ "base64": exact_runner::agent::base64(bytes) }),
                None => json!({ "error": "ENOENT" }),
            },
            Some("fs.atomicWriteFile") | Some("fs.writeFile") | Some("fs.appendFile") => {
                let text = op["args"]["text"].as_str().unwrap_or_default();
                self.0.insert(path, text.as_bytes().to_vec());
                Json::Null
            }
            Some("fs.rm") => {
                self.0.remove(&path);
                Json::Null
            }
            _ => Json::Null,
        };
        Outcome::Storage(reply.to_string().into_bytes())
    }
}

fn finish(
    bot: &mut PushBot,
    store: &mut Store,
    target: Target,
    source: &str,
    answer: Result<Option<Answer>, exact_runner::DataError>,
    files: &mut Files,
) -> Result<Option<Answer>, exact_runner::DataError> {
    let mut answer = answer;
    loop {
        match answer {
            Ok(Some(Answer::Later(request))) if request.storage.is_some() => {
                let outcome = files.answer(&request);
                answer = bot.parse_fetch_for(target, request.fetch, store, source, &[], outcome);
            }
            other => return other,
        }
    }
}

#[test]
fn the_rust_list_names_the_terms_and_every_source() {
    let mut expected = crate::app::kept_views::SOURCES.to_vec();
    expected.extend(["termsDocument", "siteActions"]);
    expected.extend(crate::app::crash::SOURCES);
    expected.extend(super::SOURCES);
    expected.push("updateGate");
    expected.push("setTimeOffset");
    expected.extend(crate::features::bots::SOURCES);
    expected.extend(crate::features::my::SOURCES);
    expected.extend(crate::features::billing::SOURCES);
    expected.extend(crate::features::materials::SOURCES);
    expected.extend(crate::features::applications::SOURCES);
    expected.extend(crate::features::files::SOURCES);
    expected.extend(crate::app::intents::SOURCES);
    expected.extend(crate::features::a2ui::SOURCES);
    expected.extend(crate::features::chat::SOURCES);
    expected.extend(crate::features::vault::SOURCES);
    expected.extend(crate::features::code::SOURCES);
    expected.extend(crate::features::github::SOURCES);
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
    const TYPESCRIPT_SOURCES: &[&str] = &[];
    let missing: Vec<&&str> = declared
        .iter()
        .filter(|name| !RUST_SOURCES.contains(name) && !TYPESCRIPT_SOURCES.contains(name))
        .collect();
    assert!(missing.is_empty(), "the contract declares sources Rust does not answer: {missing:?}");
}

#[test]
fn access_asks_consents_and_bot_access_at_once_and_answers_the_access_shape() {
    let mut bot = PushBot::default();
    let mut s = signed_in();
    let target = Target::Resource(0);
    let consents = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    assert!(consents.url.ends_with("/me/consents"));
    let rest = bot.more_for(target);
    assert_eq!(rest.len(), 1);
    assert!(rest[0].url.ends_with("/me/bot-access"));
    let terms = json!({ "terms": { "version": "1.3", "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x" } });
    assert!(bot.parse_fetch_for(target, consents.fetch, &mut s, "access", &[], ok(terms)).unwrap().is_none());
    let answer = bot.parse_fetch_for(target, rest[0].fetch, &mut s, "access", &[], ok(json!({ "status": "ADMITTED" })));
    let value = now(finish(&mut bot, &mut s, target, "access", answer, &mut Files::default()).unwrap().unwrap());
    assert_eq!(
        value,
        crate::shapes::ContractValue::to_value(&crate::shapes::Access {
            kind: crate::shapes::AccessKind::Admitted,
            step: String::new(),
            invite_failed: false,
            session_end_reason: None,
            terms_version: Some("1.3".into()),
            unconfirmed: None,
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
    let consents = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    let rest = bot.more_for(target);
    let reply = reply(500, json!({ "error": { "code": "X", "message": "down" } }));
    assert!(bot.parse_fetch_for(target, consents.fetch, &mut s, "access", &[], reply).unwrap().is_none());
    let answer = bot.parse_fetch_for(target, rest[0].fetch, &mut s, "access", &[], ok(json!({})));
    let error = finish(&mut bot, &mut s, target, "access", answer, &mut Files::default()).unwrap_err();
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
fn entering_an_invite_accepts_the_web_link_the_old_link_and_the_code() {
    for text in ["https://push.devcyjoon.tech/invite/abcd1234", "pushbot://invite/abcd1234", " abcd1234 "] {
        let mut bot = PushBot::default();
        let mut s = signed_in();
        let entered = now(bot
            .answer_for(Target::Mutation(0), &mut s, "enterInvite", &[exact_runner::Value::str(text)])
            .unwrap());
        assert_eq!(entered, crate::shapes::ContractValue::to_value(&crate::shapes::Done { ok: true }));
        assert_eq!(s.get("invite"), Some("ABCD1234"), "{text}");
    }
}

#[test]
fn a_refused_invite_text_answers_not_ok_and_changes_no_secret() {
    let mut bot = PushBot::default();
    let mut s = signed_in();
    let answer = now(bot
        .answer_for(
            Target::Mutation(0),
            &mut s,
            "enterInvite",
            &[exact_runner::Value::str("https://x.dev/invite/ABCD1234")],
        )
        .unwrap());
    assert_eq!(answer, crate::shapes::ContractValue::to_value(&crate::shapes::Done { ok: false }));
    assert_eq!(s.get("invite"), None);
}

#[test]
fn the_waiting_screen_reads_no_clipboard_and_has_no_paste_button() {
    let gate = include_str!("../components/gate.contract");
    let waiting = gate.split("component WaitingScreen").nth(1).expect("WaitingScreen");
    let waiting = waiting.split("component AccessErrorScreen").next().unwrap();
    assert!(!waiting.to_ascii_lowercase().contains("clipboard"), "{waiting}");
    assert!(!waiting.to_ascii_lowercase().contains("paste"), "{waiting}");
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
    let first = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    let second = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    let older = bot.more_for(target);
    let newer = bot.more_for(target);
    assert_eq!((older.len(), newer.len()), (1, 1));
    assert_ne!(older[0].fetch, newer[0].fetch);
    let terms = json!({ "terms": { "version": "1.3", "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x" } });
    assert!(bot
        .parse_fetch_for(target, first.fetch, &mut s, "access", &[], ok(terms.clone()))
        .unwrap()
        .is_none());
    assert!(bot
        .parse_fetch_for(target, older[0].fetch, &mut s, "access", &[], ok(json!({ "status": "ADMITTED" })))
        .unwrap()
        .is_some());
    assert!(bot.parse_fetch_for(target, second.fetch, &mut s, "access", &[], ok(terms)).unwrap().is_none());
    assert!(bot
        .parse_fetch_for(target, newer[0].fetch, &mut s, "access", &[], ok(json!({ "status": "ADMITTED" })))
        .unwrap()
        .is_some());
}

#[test]
fn a_native_runner_that_lets_the_first_call_go_answers_the_second_with_the_reply() {
    let mut bot = PushBot::default();
    let mut s = signed_in();
    let target = Target::Resource(0);
    let first = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    let second = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    let older = bot.more_for(target);
    let newer = bot.more_for(target);
    assert_ne!(first.fetch, second.fetch);
    let still = [
        exact_runner::InFlight {
            target,
            source: "access",
            args: &[],
            fetch: second.fetch,
            continuation: None,
            call: None,
        },
        exact_runner::InFlight {
            target,
            source: "access",
            args: &[],
            fetch: newer[0].fetch,
            continuation: None,
            call: None,
        },
    ];
    bot.forgotten(&s, &still);
    let terms = json!({ "terms": { "version": "1.3", "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x" } });
    assert!(bot.parse_fetch_for(target, second.fetch, &mut s, "access", &[], ok(terms)).unwrap().is_none());
    let answer = bot.parse_fetch_for(target, newer[0].fetch, &mut s, "access", &[], ok(json!({ "status": "ADMITTED" })));
    let done = finish(&mut bot, &mut s, target, "access", answer, &mut Files::default()).unwrap();
    assert!(matches!(done, Some(Answer::Now(_))));
    assert!(bot.parse_for(target, &mut s, "access", &[], ok(json!({}))).is_err());
    assert!(bot.parse_fetch_for(target, older[0].fetch, &mut s, "access", &[], ok(json!({}))).is_err());
}

#[test]
fn the_social_buttons_follow_apple_and_google_brand_rules() {
    let gate = include_str!("../components/gate.contract");
    assert!(!gate.contains("ids.providers.apple.active"));
    assert!(!gate.contains("getIdentityCapabilities"));
    assert!(gate.contains("label=t(\"auth.signIn.google\")"));
    assert!(gate.contains("bg=\"light-dark(#FFFFFF, #131314)\""));
    assert!(gate.contains("fg=\"light-dark(#1F1F1F, #E3E3E3)\""));
    assert!(gate.contains("borderColor=\"light-dark(#747775, #8E918F)\""));
}

#[test]
fn the_phone_step_explains_identity_and_duplicate_signup_checks() {
    let gate = include_str!("../components/gate.contract");
    assert!(gate.contains("t(\"auth.phone.purpose\")"));
}

#[test]
fn only_a_successful_contact_link_re_reads_access_after_the_code() {
    let gate = include_str!("../components/gate.contract");
    let after = gate.split("action afterVerify").nth(1).expect("afterVerify");
    let body = after.split("action leave").next().unwrap();
    assert_eq!(body.matches("sessionChanged()").count(), 1);
    let (ok, failure) = body.split_once("else if r.kind").unwrap();
    assert!(ok.contains("if contact\n            sessionChanged()"));
    assert!(!failure.contains("sessionChanged()"));
}

#[test]
fn the_native_runner_calls_forgotten_once_per_let_go_and_the_newer_call_still_takes_its_reply_by_fetch() {
    let mut bot = PushBot::default();
    let mut s = signed_in();
    let target = Target::Resource(0);
    let first = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    let second = later(bot.answer_for(target, &mut s, "access", &[]).unwrap());
    let older = bot.more_for(target);
    let newer = bot.more_for(target);
    let still = exact_runner::InFlight {
        target,
        source: "access",
        args: &[],
        fetch: second.fetch,
        continuation: None,
        call: None,
    };
    bot.forgotten(&s, std::slice::from_ref(&still));
    assert!(bot.parse_fetch_for(target, first.fetch, &mut s, "access", &[], ok(json!({}))).is_err());
    assert!(bot.parse_fetch_for(target, older[0].fetch, &mut s, "access", &[], ok(json!({}))).is_err());
    let terms = json!({ "terms": { "version": "1.3", "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x" } });
    assert!(bot.parse_fetch_for(target, second.fetch, &mut s, "access", &[], ok(terms)).unwrap().is_none());
    assert_ne!(newer[0].fetch, first.fetch);
    assert!(bot
        .parse_fetch_for(target, newer[0].fetch, &mut s, "access", &[], ok(json!({ "status": "ADMITTED" })))
        .unwrap()
        .is_some());
}

fn expo_body(environment: Option<&str>, build_is_sandbox: bool) -> Json {
    let module = shapes::PushSubscription {
        android: None,
        apple: Some(shapes::ApplePushSubscription {
            app_id: "app.push.bot".into(),
            device_token: "aa".into(),
            environment: environment.map(Into::into),
            installation_id: "i1".into(),
        }),
    };
    let expo = Expo {
        project_id: "p1".into(),
        development: build_is_sandbox,
    };
    body_of(&expo::request(&super::subscription(Some(&module.to_value())), &expo).unwrap())
}

#[test]
fn the_apns_environment_the_phone_read_decides_the_expo_sandbox_flag_and_the_build_setting_answers_without_it() {
    let flag = |environment, build| expo_body(environment, build)["development"].as_bool().unwrap();
    assert_eq!((flag(Some("development"), false), flag(Some("production"), true)), (true, false));
    assert_eq!((flag(None, true), flag(None, false)), (true, false));
}

#[test]
fn a_production_build_sends_expo_the_same_request_as_without_the_phone_s_answer() {
    assert_eq!(expo_body(Some("production"), false), expo_body(None, false));
}

#[test]
fn signing_out_with_a_silent_server_gives_up_in_eight_seconds_and_leaves_the_phone_signed_out() {
    let mut secrets = crate::app::world::signed_in();
    secrets.push((PUSH_TOKEN_SECRET, "made-up-token".into()));
    let asked = Rc::new(RefCell::new(Vec::new()));
    let seen = asked.clone();
    let mut world = World::new(&secrets, move |request| {
        let (_, path) = request.url.split_once("/api/v1/")?;
        seen.borrow_mut().push((path.to_string(), request.timeout_ms));
        Some(Outcome::Failed {
            kind: FailureKind::Timeout,
            message: "timed out".into(),
        })
    });
    world.run(SignOut::default());
    assert_eq!(
        *asked.borrow(),
        [("me/devices/unregister".to_string(), Some(8_000)), ("auth/logout".to_string(), Some(8_000))]
    );
    assert!(Sessions::load(&world.store).is_none());
    assert_eq!(world.store.get(PUSH_TOKEN_SECRET), None);
}
