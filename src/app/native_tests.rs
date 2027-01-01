use std::path::Path;
use std::sync::Arc;

use exact_kernel::Kernel;
use exact_runner::{ControlValue, Event, Outcome, Picked, Runner};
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

pub(super) fn storage(op: &[u8]) -> Outcome {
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
    let mut waiting = std::collections::BTreeMap::new();
    for round in 1..=12 {
        for sent in runner.take_requests() {
            let told = match sent.request.storage.as_deref() {
                Some(op) => storage(op),
                None if sent.request.continuation.is_some() => {
                    waiting.extend(sent.request.continuation.map(|token| (token, sent.ticket)));
                    continue;
                }
                None if sent.request.is_native() => continue,
                None => answer(&sent.request.url, opens_at),
            };
            let _ = runner.fulfill(sent.ticket, told);
        }
        for (token, _) in runner.release_work() {
            if let Some(ticket) = waiting.remove(&token) {
                let _ = runner.fulfill(ticket, exact_runner::Dispatch::again_outcome());
            }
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

pub(super) fn press(runner: &mut Runner<PushBot>, id: &str) {
    let key = *runner.kernel().find_by_test_id(id).last().unwrap_or_else(|| panic!("no {id}"));
    let view = runner.kernel().node_by_key(key).unwrap().id;
    runner.dispatch(view, Event::Press).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

pub(super) fn input(runner: &mut Runner<PushBot>, id: &str, value: ControlValue, change: bool) {
    let key = *runner.kernel().find_by_test_id(id).last().unwrap_or_else(|| {
        let ids = [
            "home",
            "bot-hero",
            "bots-error-retry",
            "home-new-bot",
            "composer",
            "chat",
            "composer-attach",
            "chat-attach-input",
            "close",
            "tab-bots",
            "root",
        ];
        let seen: Vec<_> = ids.iter().filter(|i| !runner.kernel().find_by_test_id(i).is_empty()).collect();
        let log: Vec<_> = runner.journal().filter(|l| l.contains("refused") || l.contains("failed")).collect();
        panic!("no {id}; seen {seen:?}; {log:#?}")
    });
    let view = runner.kernel().node_by_key(key).unwrap().id;
    let event = if change { Event::Change(value) } else { Event::Input(value) };
    runner.dispatch(view, event).unwrap_or_else(|e| panic!("{id}: {e:?}"));
}

#[derive(Default)]
pub(super) struct Wire {
    pub(super) held: Vec<u64>,
    pub(super) uploads: usize,
    pub(super) paths: Vec<String>,
    pub(super) posts: usize,
    pub(super) clipboard_reads: usize,
    pub(super) refused_clipboard: bool,
    pub(super) at: f64,
}

fn bot() -> Value {
    json!({ "id": "b1", "kind": "push", "displayName": "Push Bot", "companyName": "", "color": null, "postingId": null, "notificationsMuted": false, "revision": 1, "createdAt": "2026-12-01T00:00:00Z", "lastActivityAt": "2026-12-03T00:00:00Z", "lastMessage": null, "unread": false, "activity": null, "outcome": null, "posting": null, "fit": null })
}

fn chat_answer(url: &str) -> Outcome {
    match url.rsplit("/v1/").next().unwrap_or_default().split('?').next().unwrap_or_default() {
        "billing" => reply(
            200,
            json!({ "data": { "plan": "FREE", "monthlyMicroCredits": 600000, "spentMicroCredits": 0, "paymentsEnabled": true, "source": null, "sourceBundleId": null } }),
        ),
        "bots" => reply(200, json!({ "data": [bot()] })),
        "bots/b1" => reply(200, json!({ "data": bot() })),
        "bots/b1/transcript" => reply(200, json!({ "data": [], "page": { "nextCursor": null, "hasMore": false }, "live": null })),
        "materials" => reply(
            200,
            json!({ "data": { "counts": { "doc": 0, "bookmark": 0, "link": 0 }, "sections": [
                { "section": "doc", "items": [], "nextCursor": null },
                { "section": "bookmark", "items": [], "nextCursor": null },
                { "section": "link", "items": [], "nextCursor": null }
            ] } }),
        ),
        "me/consents" => reply(
            200,
            json!({ "data": { "aiTransfer": { "version": "2.0", "at": "2026-12-21T00:00:00Z", "aiTransferValid": true }, "updatedAt": null, "terms": { "version": "1.3", "age14At": "x", "serviceTermsAt": "x", "privacyAt": "x", "marketing": false, "marketingAt": null } } }),
        ),
        _ => answer(url, ""),
    }
}

pub(super) fn chat_boot() -> Runner<PushBot> {
    let plan = contract::compile_path(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.contract")).expect("compiles");
    let session = json!({ "accessToken": "a", "refreshToken": "r", "accessExpiresAt": 9.0e15 }).to_string();
    let store = vec![("session".into(), session.into_bytes())];
    let mut runner = Runner::boot_stored(plan, PushBot::default(), Kernel::with_monospace(), store, Default::default(), "/").expect("boots");
    runner.set_module_target("ios");
    runner.listen(Arc::new(|| {}));
    runner
}

pub(super) fn pump(runner: &mut Runner<PushBot>, wire: &mut Wire) {
    for _ in 0..12 {
        for sent in runner.take_requests() {
            let told = match sent.request.storage.as_deref() {
                Some(op) => storage(op),
                None if sent.request.is_native() => {
                    let asked = String::from_utf8_lossy(&sent.request.body).into_owned();
                    if asked.contains("readText") {
                        wire.clipboard_reads += 1;
                        if wire.refused_clipboard {
                            let _ = runner.fulfill(sent.ticket, reply(500, json!({})));
                        }
                        continue;
                    }
                    let told = if asked.contains("pdfText") {
                        json!({ "ok": true, "pageCount": 1, "pages": [{ "index": 0, "chars": 100, "picture": false }] })
                    } else {
                        json!({ "ok": true })
                    };
                    reply(200, told)
                }
                None if sent.request.continuation.is_some() => continue,
                None if sent.request.url.contains("/sources") && sent.request.method == "POST" => {
                    wire.uploads += 1;
                    if let Some(path) = &sent.request.body_from {
                        wire.paths.push(path.clone());
                    }
                    wire.held.push(sent.ticket);
                    continue;
                }
                None if sent.request.url.ends_with("messages/stream") => {
                    wire.posts += 1;
                    continue;
                }
                None => chat_answer(&sent.request.url),
            };
            let _ = runner.fulfill(sent.ticket, told);
        }
        let _ = runner.apply_announced();
        wire.at += 100.3;
        let _ = runner.advance(wire.at);
    }
}

#[test]
fn the_link_sheet_opens_whether_the_clipboard_answers_late_or_refuses() {
    for refused in [false, true] {
        let mut runner = chat_boot();
        let mut wire = Wire {
            refused_clipboard: refused,
            ..Wire::default()
        };
        pump(&mut runner, &mut wire);
        press(&mut runner, "bot-hero");
        pump(&mut runner, &mut wire);
        press(&mut runner, "chip-link");
        pump(&mut runner, &mut wire);
        assert!(wire.clipboard_reads > 0, "the data crate reads the clipboard");
        assert_eq!(runner.kernel().find_by_test_id("qs-url").len(), 1, "refused {refused}");
    }
}

#[test]
fn the_iphone_shell_gets_the_data_crate_alone() {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app.ts");
    assert!(
        !script.exists(),
        "with app.ts the shell wraps PushBot in exact_data::Mixed, which drops an upload kept for a chat that was left"
    );
}

#[test]
fn a_message_goes_out_after_its_chat_was_left_while_the_file_uploaded() {
    for (name, before, after) in [
        ("return then land", &["close", "tab-materials", "tab-bots", "bot-hero"][..], &[][..]),
        ("land then return", &["close", "tab-materials", "tab-bots"][..], &["bot-hero"][..]),
        ("return twice", &["close", "bot-hero", "close", "bot-hero"][..], &[][..]),
    ] {
        let mut runner = chat_boot();
        let mut wire = Wire::default();
        pump(&mut runner, &mut wire);
        press(&mut runner, "bot-hero");
        pump(&mut runner, &mut wire);
        let file = Picked {
            path: "app:/tmp/picked/1-1.pdf".into(),
            name: "resume.pdf".into(),
            mime: "application/pdf".into(),
            size: 52.0,
            width: None,
            height: None,
            duration: None,
        };
        press(&mut runner, "composer-attach");
        pump(&mut runner, &mut wire);
        input(&mut runner, "chat-attach-input", ControlValue::Files(vec![file]), true);
        pump(&mut runner, &mut wire);
        input(&mut runner, "composer", ControlValue::from("made up"), false);
        press(&mut runner, "composer-send");
        pump(&mut runner, &mut wire);
        for id in before {
            press(&mut runner, id);
            pump(&mut runner, &mut wire);
        }
        let ticket = wire.held.pop().expect("the upload");
        runner.fulfill(ticket, reply(201, json!({ "data": { "id": "s9" } }))).unwrap();
        pump(&mut runner, &mut wire);
        for id in after {
            press(&mut runner, id);
            pump(&mut runner, &mut wire);
        }
        assert_eq!(
            (wire.uploads, wire.posts),
            (1, 1),
            "{name}: kept by the runner {}",
            runner.journal().filter(|l| l.contains("keep request")).count()
        );
    }
}
