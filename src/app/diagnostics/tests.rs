use exact_runner::{Outcome, Response};
use serde_json::{json, Value};

use super::*;
use crate::app::flow::Reply;
use crate::app::runtime::Start;
use crate::app::world::{signed_in, World, BASE, NOW};
use crate::shapes::ContractValue;
use crate::shared::api::errors::{ApiFailure, ErrorKind};
use crate::shared::testing::{offline, reply};
use crate::shared::utils::constants::LEGAL_VERSION;

fn run_source(world: &mut World, source: &str) -> Reply {
    let start = crate::features::auth::start(&mut world.app, &mut world.store, source, &[])
        .unwrap_or_else(|| panic!("{source} is an auth source"))
        .unwrap();
    match start {
        Start::Flow(flow) => {
            let id = world.spawn_boxed(flow);
            world.settle();
            world.done.remove(&id).expect("the flow finished")
        }
        Start::Now(value) => Reply::Answer(Ok(value)),
    }
}

fn run_me(world: &mut World) -> Reply {
    let start = crate::features::my::start(&mut world.app, &mut world.store, "meProfile", &[])
        .expect("meProfile is a my source")
        .unwrap();
    match start {
        Start::Flow(flow) => {
            let id = world.spawn_boxed(flow);
            world.settle();
            world.done.remove(&id).expect("the flow finished")
        }
        Start::Now(value) => Reply::Answer(Ok(value)),
    }
}

fn offline_world() -> World {
    World::new(&signed_in(), |_request| Some(offline("offline")))
}

fn admitted_world() -> World {
    World::new(&signed_in(), |request| {
        let path = request.url.replace(BASE, "");
        let body = if path.ends_with("/me/consents") {
            json!({ "data": { "terms": { "version": LEGAL_VERSION, "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x" } } })
        } else if path.ends_with("/me/bot-access") {
            json!({ "data": { "status": "ADMITTED" } })
        } else if path.ends_with("/me/profile") {
            json!({ "data": {} })
        } else {
            json!({ "data": {} })
        };
        Some(reply(200, body))
    })
}

fn stored_json(world: &World) -> Value {
    let bytes = world.stored.get(FILE).expect("the diagnostics file is written");
    serde_json::from_slice(bytes).expect("the diagnostics file is JSON")
}

#[test]
fn the_access_reply_returns_before_the_diagnostics_file_is_written() {
    let mut world = offline_world();
    let reply = run_source(&mut world, "access");
    assert!(matches!(reply, Reply::Access(Err(_))));
    assert!(!world.stored.contains_key(FILE), "the screen changes before the diagnostics file is written");
    assert!(matches!(run_source(&mut world, "access"), Reply::Access(Err(_))));
    let runs = parse_runs(&stored_json(&world)).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].steps.len(), 1);
    assert_eq!(runs[0].steps[0].step, "access");
    assert_eq!(runs[0].steps[0].code.as_deref(), Some("network"));
}

#[test]
fn an_offline_access_leaves_the_network_code_and_a_successful_retry_clears_it() {
    let mut world = offline_world();
    let reply = run_source(&mut world, "access");
    assert!(matches!(reply, Reply::Access(Err(_))));
    assert!(!world.stored.contains_key(FILE));
    assert!(matches!(run_source(&mut world, "access"), Reply::Access(Err(_))));
    let runs = parse_runs(&stored_json(&world)).unwrap();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].steps.len(), 1);
    assert_eq!(runs[0].steps[0].step, "access");
    assert_eq!(runs[0].steps[0].code.as_deref(), Some("network"));

    let mut world = admitted_world();
    let reply = run_source(&mut world, "access");
    assert!(matches!(reply, Reply::Access(Ok(_))));
    assert!(!world.stored.contains_key(FILE));
    let reply = run_me(&mut world);
    assert!(matches!(reply, Reply::Answer(Ok(_))));
    assert!(world.stored.contains_key(FILE), "the push step has not run yet");
    let reply = run_source(&mut world, "startupPush");
    assert!(matches!(reply, Reply::Answer(Ok(_))));
    assert!(!world.stored.contains_key(FILE), "a successful start clears the record");
}

#[test]
fn a_retry_after_a_failure_clears_the_record() {
    let mut world = offline_world();
    assert!(matches!(run_source(&mut world, "access"), Reply::Access(Err(_))));
    assert!(!world.stored.contains_key(FILE));
    world.route = Box::new(|request| {
        let path = request.url.replace(BASE, "");
        let body = if path.ends_with("/me/consents") {
            json!({ "data": { "terms": { "version": LEGAL_VERSION, "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x" } } })
        } else if path.ends_with("/me/bot-access") {
            json!({ "data": { "status": "ADMITTED" } })
        } else {
            json!({ "data": {} })
        };
        Some(reply(200, body))
    });
    assert!(matches!(run_source(&mut world, "access"), Reply::Access(Ok(_))));
    let kept = parse_runs(&stored_json(&world)).unwrap();
    assert_eq!(kept[0].steps[0].code.as_deref(), Some("network"));
    assert!(matches!(run_me(&mut world), Reply::Answer(Ok(_))));
    assert!(matches!(run_source(&mut world, "startupPush"), Reply::Answer(Ok(_))));
    assert!(!world.stored.contains_key(FILE));
}

#[test]
fn a_signed_out_start_clears_only_after_the_push_step() {
    let mut world = World::new(&[], |_request| Some(reply(200, json!({ "data": {} }))));
    let reply = run_source(&mut world, "access");
    assert!(matches!(reply, Reply::Access(Ok(access)) if access.kind == AccessKind::SignedOut));
    assert!(!world.stored.contains_key(FILE));
    assert!(matches!(run_source(&mut world, "access"), Reply::Access(Ok(access)) if access.kind == AccessKind::SignedOut));
    assert!(world.stored.contains_key(FILE));
    assert!(matches!(run_source(&mut world, "startupPush"), Reply::Answer(Ok(_))));
    assert!(!world.stored.contains_key(FILE));
}

#[test]
fn a_push_failure_keeps_the_record_and_a_successful_retry_clears_it() {
    let mut world = admitted_world();
    assert!(matches!(run_source(&mut world, "access"), Reply::Access(Ok(_))));
    assert!(matches!(run_me(&mut world), Reply::Answer(Ok(_))));
    world.native = Box::new(|_request| {
        Some(Outcome::Response(Response {
            status: 200,
            headers: vec![],
            body: br#"{"error":"NotAllowedError"}"#.to_vec(),
        }))
    });
    assert!(matches!(run_source(&mut world, "startupPush"), Reply::Answer(Ok(_))));
    assert!(matches!(run_source(&mut world, "access"), Reply::Access(Ok(_))));
    let runs = parse_runs(&stored_json(&world)).unwrap();
    let push = runs[0].steps.iter().find(|step| step.step == "push").expect("the push step is recorded");
    assert_eq!(push.code.as_deref(), Some("unavailable"));

    world.native = Box::new(|_request| {
        let body = json!({ "available": true, "state": "granted" });
        Some(Outcome::Response(Response {
            status: 200,
            headers: vec![],
            body: body.to_string().into_bytes(),
        }))
    });
    assert!(matches!(run_source(&mut world, "startupPush"), Reply::Answer(Ok(_))));
    assert!(!world.stored.contains_key(FILE));
}

#[test]
fn only_the_five_most_recent_cold_starts_are_kept() {
    let mut stored = std::collections::BTreeMap::new();
    for index in 0..6 {
        let mut world = offline_world();
        world.now = NOW + index as f64 * 1000.0;
        world.stored = stored;
        assert!(matches!(run_source(&mut world, "access"), Reply::Access(Err(_))));
        assert!(matches!(run_source(&mut world, "access"), Reply::Access(Err(_))));
        stored = world.stored;
    }
    let value: Value = serde_json::from_slice(stored.get(FILE).unwrap()).unwrap();
    let runs = parse_runs(&value).unwrap();
    assert_eq!(runs.len(), MAX_RUNS);
    assert_eq!(runs.first().unwrap().started_at, NOW + 1000.0);
    assert_eq!(runs.last().unwrap().started_at, NOW + 5000.0);
}

#[test]
fn the_record_keeps_server_codes_but_never_tokens_phone_numbers_or_email_addresses() {
    let mut world = World::new(&signed_in(), |_request| {
        Some(reply(
            500,
            json!({ "error": {
                    "code": "TEMPORARILY_UNAVAILABLE",
                    "message": "ExponentPushToken[secret] 010-1234-5678 user@example.com"
                } }),
        ))
    });
    assert!(matches!(run_source(&mut world, "access"), Reply::Access(Err(_))));
    assert!(matches!(run_source(&mut world, "access"), Reply::Access(Err(_))));
    let bytes = world.stored.get(FILE).unwrap();
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(text.contains("TEMPORARILY_UNAVAILABLE"));
    for secret in ["ExponentPushToken", "010-1234-5678", "user@example.com"] {
        assert!(!text.contains(secret), "{secret} leaked into {text}");
    }
    let value: Value = serde_json::from_slice(bytes).unwrap();
    let attachment = startup_diagnostics(&value);
    assert!(attachment.contains("access"));
    assert!(attachment.contains("TEMPORARILY_UNAVAILABLE"));
    for secret in ["ExponentPushToken", "010-1234-5678", "user@example.com"] {
        assert!(!attachment.contains(secret), "{secret} leaked into {attachment}");
    }
}

#[test]
fn a_code_that_is_not_a_server_code_falls_back_to_the_http_status() {
    let failure = ApiFailure {
        kind: ErrorKind::Server,
        status: 500,
        code: "010-1234-5678".into(),
        message: "user@example.com".into(),
        user_message: None,
        details: None,
    };
    assert_eq!(failure_code(&failure), "HTTP_500");
    let embedded_phone = ApiFailure {
        code: "USER_01012345678".into(),
        ..failure.clone()
    };
    assert_eq!(failure_code(&embedded_phone), "HTTP_500");
    let token = ApiFailure {
        code: "A1B2C3D4E5F60718A1B2C3D4E5F60718".into(),
        ..failure.clone()
    };
    assert_eq!(failure_code(&token), "HTTP_500");
    let network = ApiFailure {
        kind: ErrorKind::Network,
        status: 0,
        code: "NETWORK_ERROR".into(),
        message: String::new(),
        user_message: None,
        details: None,
    };
    assert_eq!(failure_code(&network), "network");
    let aborted = ApiFailure {
        code: "ABORTED".into(),
        ..network.clone()
    };
    assert_eq!(failure_code(&aborted), "ABORTED");
}

#[test]
fn diagnostics_never_add_a_network_request() {
    let mut world = offline_world();
    assert!(matches!(run_source(&mut world, "access"), Reply::Access(Err(_))));
    assert!(matches!(run_source(&mut world, "access"), Reply::Access(Err(_))));
    assert!(world.stored.contains_key(FILE));
    assert!(!world.calls.is_empty());
    for call in &world.calls {
        assert!(!call.path.contains("diagnostics"), "{}", call.path);
        assert!(!call.body.to_string().contains("diagnostics"), "{}", call.body);
    }
}

#[test]
fn signing_out_removes_the_record() {
    let mut world = World::new(&signed_in(), |_request| Some(reply(200, json!({ "data": {} }))));
    world.stored.insert(
        FILE.into(),
        br#"{"runs":[{"startedAt":1,"appVersion":"1.0.0","build":"1","steps":[{"step":"access","ms":1,"code":"network"}]}]}"#.to_vec(),
    );
    let stored: Value = serde_json::from_slice(world.stored.get(FILE).unwrap()).unwrap();
    world.app.startup.runs = parse_runs(&stored).unwrap();
    assert_eq!(world.run(crate::features::auth::SignOut::default()), Reply::SignedOut);
    assert!(!world.stored.contains_key(FILE));
    assert!(world.app.startup.runs.is_empty());
}

#[test]
fn the_push_step_reads_the_permission_state_and_records_it() {
    let mut world = World::new(&signed_in(), |_request| Some(reply(200, json!({ "data": {} }))));
    world.native = Box::new(|request| {
        let call: Value = serde_json::from_slice(&request.body).unwrap_or_default();
        let name = call.get("send").or_else(|| call.get("source")).and_then(Value::as_str).unwrap_or_default();
        let body = if name == "pushPermissionState" {
            json!({ "available": true, "state": "granted" })
        } else {
            json!({ "error": "NotSupportedError" })
        };
        Some(Outcome::Response(Response {
            status: 200,
            headers: vec![],
            body: body.to_string().into_bytes(),
        }))
    });
    let reply = run_source(&mut world, "startupPush");
    let Reply::Answer(Ok(value)) = reply else {
        panic!("expected a push permission answer, got {reply:?}");
    };
    let status = crate::shapes::PushPermissionStatus::from_value(&value).unwrap();
    assert!(status.available);
    assert_eq!(status.state, "granted");
    assert!(matches!(run_source(&mut world, "startupPush"), Reply::Answer(Ok(_))));
    let runs = parse_runs(&stored_json(&world)).unwrap();
    assert_eq!(runs[0].steps[0].step, "push");
    assert_eq!(runs[0].steps[0].code, None);
}

#[test]
fn a_dropped_row_is_logged_with_only_screen_build_and_count() {
    let mut world = World::new(&signed_in(), |_request| {
        Some(reply(
            200,
            json!({"data": [
                {"id": "s1", "title": "정상", "status": "idle"},
                {"title": "깨진 행", "status": "idle"}
            ]}),
        ))
    });
    world.app.build = "7".into();
    let start = crate::features::code::start(&mut world.app, &mut world.store, "codeSessions", &[])
        .expect("codeSessions is a code source")
        .unwrap();
    let Start::Flow(flow) = start else {
        panic!("codeSessions starts a flow");
    };
    let id = world.spawn_boxed(flow);
    world.settle();
    let reply = world.done.remove(&id).expect("the flow finished");
    let Reply::Answer(Ok(value)) = reply else {
        panic!("codeSessions answered, got {reply:?}");
    };
    let sessions = crate::shapes::CodeSessions::from_value(&value).unwrap();
    assert_eq!(sessions.items.len(), 1);
    assert_eq!(sessions.items[0].id, "s1");
    let text = startup_diagnostics(&world.app.startup.to_json());
    assert!(text.contains("drop code 7 1"), "{text}");
    assert!(!text.contains("깨진 행"), "{text}");
    assert!(!text.contains("s1"), "{text}");
    let stored = startup_diagnostics(&stored_json(&world));
    assert!(stored.contains("drop code 7 1"), "{stored}");
}

#[test]
fn only_the_five_most_recent_drops_are_kept() {
    let mut startup = Startup::default();
    for count in 0..(MAX_DROPS as u64 + 3) {
        startup.push_drop(Dropped {
            screen: "code".into(),
            build: "1".into(),
            count,
        });
    }
    let value = startup.to_json();
    let drops = value["drops"].as_array().unwrap();
    assert_eq!(drops.len(), MAX_DROPS);
    assert_eq!(drops.first().unwrap()["count"], 3);
    assert_eq!(drops.last().unwrap()["count"], MAX_DROPS as u64 + 2);
}

#[test]
fn the_attachment_text_is_short_and_only_has_steps_and_codes() {
    let value = json!({ "runs": [
            { "startedAt": 1, "appVersion": "1.0.0", "build": "2", "steps": [
                { "step": "access", "ms": 120, "code": "network" },
                { "step": "me", "ms": 30, "code": null }
            ] },
            { "startedAt": 2, "appVersion": "1.0.0", "build": "2", "steps": [
                { "step": "access", "ms": 10, "code": "REFRESH_EXPIRED" }
            ] }
        ] });
    let text = startup_diagnostics(&value);
    assert!(text.contains("access 120ms network"));
    assert!(text.contains("me 30ms ok"));
    assert!(text.contains("access 10ms REFRESH_EXPIRED"));
    assert!(!text.contains("token"));
}
