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

fn new_session(opens_at: &str) -> Runner<PushBot> {
    let plan = contract::compile_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract")).expect("compiles");
    let session = json!({ "accessToken": "a", "refreshToken": "r", "accessExpiresAt": 9.0e15 }).to_string();
    let mut runner = Runner::boot_stored(
        plan,
        PushBot::default(),
        Kernel::with_monospace(),
        vec![("session".into(), session.into_bytes())],
        Default::default(),
        "/code/new",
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
        let runner = new_session(opens_at);
        let shown = |id: &str| runner.kernel().find_by_test_id(id).len();
        assert_eq!((shown("code-limit-blocked"), shown("composer")), (1, 0), "{opens_at}");
    }
}
