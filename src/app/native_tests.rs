use std::path::Path;
use std::sync::Arc;

use exact_kernel::Kernel;
use exact_runner::{Outcome, Runner};
use serde_json::{json, Value};

use crate::shared::testing::reply;
use crate::PushBot;

fn answer(url: &str, opens_at: &str) -> Outcome {
    match url.rsplit("/v1/").next().unwrap_or_default() {
        "me/bot-access" => reply(
            200,
            json!({ "data": { "status": "ADMITTED", "source": "OPEN", "invitesLeft": 0, "phoneVerified": true, "joinedAt": "x", "admittedAt": "x" } }),
        ),
        "me/consents" => reply(
            200,
            json!({ "data": { "updatedAt": null, "terms": { "version": "1.3", "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x", "marketing": false, "marketingAt": null } } }),
        ),
        "me/code-limits" => reply(
            200,
            json!({ "data": {
                "limits": [],
                "blocked": { "limit": "WEEK", "reason": "USED", "opensAt": opens_at, "keySource": "CREDITS" },
                "purchasedMicroCredits": 0,
                "ownKey": { "limits": [], "blocked": null },
                "codeEnabled": true
            } }),
        ),
        "documents/d1" => reply(
            200,
            json!({ "data": { "id": "d1", "revision": 1, "status": "ACTIVE", "title": "기본 이력서", "kind": "RESUME", "applicationId": null, "latestVersionId": "v1" } }),
        ),
        "documents/d1/versions?limit=1" => {
            let lines = [
                "## 학력",
                "**2023.03 ~ 재직 중**",
                "---",
                "- 첫째",
                "| 항목 | 값 |",
                "| --- | --- |",
                "| 언어 | Go |",
            ];
            let content: Vec<Value> = lines
                .iter()
                .map(|text| json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] }))
                .collect();
            reply(200, json!({ "data": [{ "content": { "type": "doc", "content": content }, "blocks": [] }] }))
        }
        "me/profile" => reply(200, json!({ "data": { "displayName": "김푸시" } })),
        "code/sessions" => reply(200, json!({ "data": [] })),
        _ => reply(404, json!({ "error": { "code": "NOT_FOUND", "message": "x" } })),
    }
}

fn storage(op: &[u8]) -> Outcome {
    let op: Value = serde_json::from_slice(op).unwrap_or_default();
    let told = match op["op"].as_str() {
        Some("fs.readdir") => json!([]),
        Some("fs.stat") | Some("fs.readFile") => json!({ "error": "ENOENT" }),
        _ => Value::Null,
    };
    Outcome::Storage(told.to_string().into_bytes())
}

fn page(route: &str, opens_at: &str) -> Runner<PushBot> {
    let plan = contract::compile_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract")).expect("compiles");
    let session = json!({ "accessToken": "a", "refreshToken": "r", "accessExpiresAt": 9.0e15 }).to_string();
    let mut runner = Runner::boot_stored(
        plan,
        PushBot::default(),
        Kernel::with_monospace(),
        vec![("session".into(), session.into_bytes())],
        Default::default(),
        route,
    )
    .expect("boots");
    runner.set_module_target("ios");
    runner.listen(Arc::new(|| {}));
    for round in 1..=12 {
        for sent in runner.take_requests() {
            let told = match sent.request.storage.as_deref() {
                Some(op) => storage(op),
                None if sent.request.continuation.is_some() || sent.request.is_native() => continue,
                None => answer(&sent.request.url, opens_at),
            };
            let _ = runner.fulfill(sent.ticket, told);
        }
        let _ = runner.apply_announced();
        let _ = runner.advance(f64::from(round) * 100.3);
    }
    runner
}

#[test]
fn a_used_up_code_limit_closes_the_input_on_a_clock_with_fractions_of_a_millisecond() {
    for opens_at in ["1970-01-05T00:00:00Z", "2099-01-01T00:00:00Z"] {
        let runner = page("/code/new", opens_at);
        let shown = |id: &str| runner.kernel().find_by_test_id(id).len();
        assert_eq!((shown("code-limit-blocked"), shown("composer")), (1, 0), "{opens_at}");
    }
}

#[test]
fn a_document_page_draws_the_marks_of_its_lines_on_the_native_runner() {
    let runner = page("/materials/view/document/d1", "");
    assert_eq!(runner.kernel().find_by_test_id("md-table").len(), 1);
    let refused: Vec<String> = runner
        .journal()
        .filter(|line| line.contains("refused") && line.contains("doc"))
        .map(|line| line.to_string())
        .collect();
    assert_eq!(refused, Vec::<String>::new());
}
