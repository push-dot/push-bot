use exact_runner::{Outcome, Response};
use serde_json::json;

use super::*;
use crate::app::world::{signed_in, World, NOW};
use crate::shared::testing::{offline, reply};

fn report_json() -> Json {
    json!({
        "appVersion": "1.2.3",
        "build": "45",
        "platform": "ios",
        "osVersion": "ios 25.0",
        "message": "forced panic for testing",
        "stack": "stack line",
        "breadcrumbs": ["access 12ms network"],
        "occurredAt": iso_string(NOW),
    })
}

fn run_source(world: &mut World, source: &str) -> Reply {
    let start = crate::app::crash::start(&mut world.app, &mut world.store, source, &[])
        .expect("a crash source")
        .expect("a crash flow");
    match start {
        Start::Flow(flow) => {
            let id = world.spawn_boxed(flow);
            world.settle();
            world.done.remove(&id).expect("the crash flow finished")
        }
        Start::Now(value) => Reply::Answer(Ok(value)),
    }
}

fn view_of(reply: Reply) -> shapes::CrashReport {
    match reply {
        Reply::Answer(Ok(value)) => shapes::CrashReport::from_value(&value).expect("a crash view"),
        other => panic!("expected a crash answer, got {other:?}"),
    }
}

fn temp_dir(name: &str) -> PathBuf {
    let mut dir = std::env::temp_dir();
    dir.push(format!("push-bot-crash-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_panic_hook_writes_a_pending_report_without_breadcrumbs() {
    let _guard = test_guard();
    let dir = temp_dir("hook");
    std::fs::create_dir_all(dir.join("diagnostics")).unwrap();
    std::fs::write(
        dir.join("diagnostics/startup.json"),
        br#"{"runs":[{"startedAt":1,"appVersion":"1.2.3","build":"45","steps":[{"step":"access","ms":12,"code":"network"}]}]}"#,
    )
    .unwrap();
    use_test_context(dir.clone(), "1.2.3", "45");
    install();
    assert!(std::panic::catch_unwind(force_panic).is_err());
    let bytes = std::fs::read(dir.join("crash/pending.json")).expect("the panic hook wrote a report");
    let value: Json = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(value["appVersion"], "1.2.3");
    assert_eq!(value["build"], "45");
    assert_eq!(value["platform"], "ios");
    assert!(value["osVersion"].as_str().is_some_and(|os| !os.is_empty()));
    assert_eq!(value["message"], FORCED_PANIC);
    assert!(value["stack"].as_str().unwrap().starts_with("at src/app/crash.rs:"), "{value}");
    assert_eq!(value["breadcrumbs"], json!([]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_debug_source_forces_a_panic_that_leaves_a_report() {
    let _guard = test_guard();
    let dir = temp_dir("debug-source");
    use_test_context(dir.clone(), "1.2.3", "45");
    install();
    let mut app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
    let mut store = crate::shared::testing::store(&[]);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = crate::app::crash::start(&mut app, &mut store, "debugCrash", &[]);
    }));
    assert!(result.is_err());
    assert!(dir.join("crash/pending.json").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reading_a_pending_report_makes_no_network_request() {
    let mut world = World::new(&signed_in(), |_| Some(reply(200, json!({ "data": {} }))));
    world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
    let view = view_of(run_source(&mut world, "crashReport"));
    assert!(view.pending);
    assert!(view.can_prompt);
    assert!(view.can_send);
    assert_eq!(view.app_version, "1.2.3");
    assert_eq!(view.build, "45");
    assert_eq!(view.message, "Rust panic");
    assert!(world.calls.is_empty(), "{:?}", world.paths());
}

#[test]
fn sending_posts_the_limited_body_once_and_deletes_the_report_on_202() {
    let mut report = report_json();
    report["message"] = json!(format!(
        "accountId=u1 user@example.com 010-1234-5678 ExponentPushToken[secret] {}",
        "m".repeat(3000)
    ));
    report["stack"] = json!("s".repeat(70000));
    report["breadcrumbs"] = json!(vec!["b".repeat(600); 60]);
    let mut world = World::new(&signed_in(), |_| Some(reply(202, json!({ "data": { "accepted": true } }))));
    world.stored.insert(FILE.into(), report.to_string().into_bytes());
    let view = view_of(run_source(&mut world, "sendCrashReport"));
    assert_eq!(view.phase, "sent");
    assert!(!world.stored.contains_key(FILE));
    assert_eq!(world.calls.len(), 1);
    let call = &world.calls[0];
    assert_eq!(call.method, "POST");
    assert_eq!(call.path, "/me/crash-reports");
    let body = &call.body;
    assert_eq!(body["appVersion"], "1.2.3");
    assert_eq!(body["build"], "45");
    assert_eq!(body["platform"], "ios");
    assert_eq!(body["occurredAt"], report["occurredAt"]);
    assert_eq!(body["message"], "Rust panic");
    assert_eq!(body["stack"], "");
    assert_eq!(body["breadcrumbs"], json!([]));
    let text = body.to_string();
    for secret in ["accountId=u1", "user@example.com", "010-1234-5678", "ExponentPushToken"] {
        assert!(!text.contains(secret), "{secret} leaked into {text}");
    }
}

#[test]
fn a_429_keeps_the_report_and_waits_for_retry_after_before_sending_again() {
    let mut world = World::new(&signed_in(), |_| {
        Some(Outcome::Response(Response {
            status: 429,
            headers: vec![("Retry-After".into(), "120".into())],
            body: json!({ "error": { "code": "RATE_LIMITED", "message": "slow" } }).to_string().into_bytes(),
        }))
    });
    world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
    let view = view_of(run_source(&mut world, "sendCrashReport"));
    assert_eq!(view.phase, "retry");
    assert!(world.stored.contains_key(FILE));
    assert!(world.stored.contains_key(RETRY_FILE));
    assert_eq!(world.calls.len(), 1);
    let again = view_of(run_source(&mut world, "sendCrashReport"));
    assert_eq!(again.phase, "retry");
    assert_eq!(world.calls.len(), 1, "no request before Retry-After");
    world.now += 121_000.0;
    world.route = Box::new(|_| Some(reply(202, json!({ "data": { "accepted": true } }))));
    let sent = view_of(run_source(&mut world, "sendCrashReport"));
    assert_eq!(sent.phase, "sent");
    assert_eq!(world.calls.len(), 2);
    assert!(!world.stored.contains_key(FILE));
}

#[test]
fn a_missing_endpoint_hides_send_and_keeps_the_file_until_it_is_seven_days_old() {
    let mut world = World::new(&signed_in(), |_| {
        Some(reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "none" } })))
    });
    world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
    let view = view_of(run_source(&mut world, "sendCrashReport"));
    assert_eq!(view.phase, "unavailable");
    assert!(!view.can_send);
    assert!(world.stored.contains_key(FILE));
    assert!(world.stored.contains_key(BLOCKED_FILE));
    let again = view_of(run_source(&mut world, "crashReport"));
    assert!(again.pending);
    assert!(!again.can_send);
    world.now += 8.0 * DAY_MS;
    let expired = view_of(run_source(&mut world, "crashReport"));
    assert!(!expired.pending);
    assert!(!world.stored.contains_key(FILE));
    assert!(!world.stored.contains_key(BLOCKED_FILE));
}

#[test]
fn a_retry_file_alone_holds_the_send_until_its_time() {
    let mut world = World::new(&signed_in(), |_| Some(reply(202, json!({ "data": { "accepted": true } }))));
    world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
    world
        .stored
        .insert(RETRY_FILE.into(), json!({ "retryAt": NOW + 60_000.0 }).to_string().into_bytes());
    let view = view_of(run_source(&mut world, "sendCrashReport"));
    assert_eq!(view.phase, "retry");
    assert!(world.calls.is_empty(), "no request before Retry-After");
    assert!(world.stored.contains_key(FILE));
}

#[test]
fn dismissing_deletes_the_pending_report() {
    let mut world = World::new(&signed_in(), |_| Some(reply(200, json!({ "data": {} }))));
    world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
    world.stored.insert(BLOCKED_FILE.into(), br#"{"blockedAt":1}"#.to_vec());
    let view = view_of(run_source(&mut world, "dismissCrashReport"));
    assert!(!view.pending);
    assert!(!world.stored.contains_key(FILE));
    assert!(!world.stored.contains_key(BLOCKED_FILE));
}

#[test]
fn a_bad_report_is_deleted_without_retry() {
    let mut world = World::new(&signed_in(), |_| {
        Some(reply(400, json!({ "error": { "code": "VALIDATION_ERROR", "message": "bad" } })))
    });
    world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
    let view = view_of(run_source(&mut world, "sendCrashReport"));
    assert_eq!(view.phase, "invalid");
    assert!(!world.stored.contains_key(FILE));
    assert_eq!(world.calls.len(), 1);
}

#[test]
fn a_network_failure_keeps_the_report_and_allows_a_later_send() {
    let mut world = World::new(&signed_in(), |_| Some(offline("offline")));
    world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
    let view = view_of(run_source(&mut world, "sendCrashReport"));
    assert_eq!(view.phase, "failed");
    assert!(view.can_send);
    assert!(world.stored.contains_key(FILE));
}

fn report_from_hook(name: &str, fail: impl FnOnce()) -> (Json, Json) {
    let _guard = test_guard();
    let dir = temp_dir(name);
    use_test_context(dir.clone(), "1.2.3", "45");
    install();
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(fail)).is_err());
    let bytes = std::fs::read(dir.join("crash/pending.json")).expect("the panic hook wrote a report");
    let _ = std::fs::remove_dir_all(&dir);
    let written: Json = serde_json::from_slice(&bytes).unwrap();
    (written, sent_body(bytes))
}

fn sent_body(report: Vec<u8>) -> Json {
    let mut world = World::new(&signed_in(), |_| Some(reply(202, json!({ "data": { "accepted": true } }))));
    world.now = now_ms();
    world.stored.insert(FILE.into(), report);
    run_source(&mut world, "sendCrashReport");
    world.calls[0].body.clone()
}

#[test]
fn a_string_slice_panic_is_reported_by_its_fixed_name() {
    let made_up = String::from("홍길동 가짜 이력서");
    let (written, body) = report_from_hook("slice", || {
        let _ = &made_up[..std::hint::black_box(1)];
    });
    for report in [written, body] {
        assert_eq!(report["message"], "is not a char boundary");
        assert!(!report.to_string().contains("홍길동"), "{report}");
    }
}

#[test]
fn an_unwrap_panic_is_reported_by_its_fixed_name() {
    let (written, body) = report_from_hook("unwrap", || {
        Err::<(), _>(std::hint::black_box("made-up chat line")).unwrap();
    });
    for report in [written, body] {
        assert_eq!(report["message"], "Result::unwrap()");
        assert!(!report.to_string().contains("made-up chat line"), "{report}");
    }
}

#[test]
fn another_formatted_panic_is_reported_as_a_rust_panic() {
    let (written, body) = report_from_hook("formatted", || {
        panic!("no row for {}", std::hint::black_box("홍길동"));
    });
    for report in [written, body] {
        assert_eq!(report["message"], "Rust panic");
        assert!(!report.to_string().contains("홍길동"), "{report}");
    }
}

#[test]
fn a_panic_with_a_number_is_reported_as_a_rust_panic() {
    let (written, body) = report_from_hook("resident", || panic!("made-up row 900101-1234567"));
    for report in [written, body] {
        assert_eq!(report["message"], "Rust panic");
        assert!(!report.to_string().contains("1234567"), "{report}");
    }
}

#[test]
fn a_stored_report_is_rebuilt_from_the_allowed_parts() {
    let mut stored = report_json();
    stored["message"] = json!("홍길동 made-up chat line 900101-1234567");
    stored["stack"] = json!("홍길동 made-up chat line 900101-1234567");
    stored["breadcrumbs"] = json!(["홍길동 made-up chat line 900101-1234567"]);
    let mut world = World::new(&signed_in(), |_| Some(reply(202, json!({ "data": { "accepted": true } }))));
    world.stored.insert(FILE.into(), stored.to_string().into_bytes());
    let view = view_of(run_source(&mut world, "crashReport"));
    let kept = String::from_utf8(world.stored[FILE].clone()).unwrap();
    let shown = format!("{} {}", view.message, view.stack_preview);
    run_source(&mut world, "sendCrashReport");
    for text in [kept, shown, world.calls[0].body.to_string()] {
        for made_up in ["홍길동", "made-up chat line", "1234567"] {
            assert!(!text.contains(made_up), "{made_up} in {text}");
        }
    }
}

#[test]
fn a_stored_report_keeps_only_a_place_in_the_allowed_form() {
    for (stack, kept) in [
        ("at src/app/crash.rs:3:5\n0: made-up frame", "at src/app/crash.rs:3:5"),
        ("at lib.rs:3:5", "at lib.rs:3:5"),
        ("at /Users/made-up/app.rs:3:5", ""),
        ("at src/app/crash.rs", ""),
    ] {
        let mut stored = report_json();
        stored["stack"] = json!(stack);
        assert_eq!(CrashReport::from_json(&stored).unwrap().stack, kept, "{stack}");
    }
}

#[test]
fn a_stored_report_with_another_kind_of_version_is_deleted_unsent() {
    for (key, value) in [("appVersion", "made-up name"), ("build", "1 made-up"), ("osVersion", "made-up 1.0")] {
        let mut stored = report_json();
        stored[key] = json!(value);
        let mut world = World::new(&signed_in(), |_| Some(reply(202, json!({ "data": { "accepted": true } }))));
        world.stored.insert(FILE.into(), stored.to_string().into_bytes());
        assert!(!view_of(run_source(&mut world, "crashReport")).pending, "{key}");
        assert!(!world.stored.contains_key(FILE), "{key}");
        assert!(world.calls.is_empty());
    }
}

#[test]
fn the_second_guard_masks_a_resident_number() {
    assert_eq!(scrub("made-up 900101-1234567", 1_790_000_000_000.0), "made-up 900101-1******");
}

#[test]
fn a_kernel_suffix_is_cut_from_the_system_version() {
    assert_eq!(reported_system("android 6.1.43-made-up"), "android 6.1.43");
    assert_eq!(reported_system("ios 25.0.0"), "ios 25.0.0");
    assert_eq!(source_file("/made-up/registry/src/serde-1.0/src/de.rs"), "de.rs");
}

#[test]
fn signing_out_deletes_the_pending_report() {
    let mut world = World::new(&signed_in(), |_| Some(reply(200, json!({ "data": {} }))));
    world.stored.insert(FILE.into(), report_json().to_string().into_bytes());
    world.stored.insert(RETRY_FILE.into(), br#"{"retryAt":1}"#.to_vec());
    world.app.crash.report = CrashReport::from_json(&report_json());
    assert_eq!(world.run(crate::features::auth::SignOut::default()), Reply::SignedOut);
    assert!(!world.stored.contains_key(FILE));
    assert!(!world.stored.contains_key(RETRY_FILE));
    assert!(world.app.crash.report.is_none());
}
