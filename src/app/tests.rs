use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use exact_kernel::Kernel;
use exact_runner::{Answer, Changed, DataError, DataSource, Runner, Store, Target, Value};

use crate::app::{App, ZONE_TOPIC};
use crate::shared::infra::constants::{ENV_FILES, ORIGIN_SETTING, TRUST_SETTING};
use crate::shared::infra::http::{Exchange, Method, Options, API_ORIGIN, SHORT_ORIGIN};
use crate::shared::infra::origin::resolve_origin;
use crate::shared::testing::{header, reply};
use crate::{shapes, PushBot};

#[test]
fn the_build_names_one_origin_and_the_grants_fetch_only_from_it() {
    let set = std::env::var(ORIGIN_SETTING).ok();
    let files: Vec<String> = ENV_FILES
        .iter()
        .map(|f| std::fs::read_to_string(format!("../{f}")).unwrap_or_default())
        .collect();
    let files: Vec<&str> = files.iter().map(String::as_str).collect();
    let trust = std::env::var(TRUST_SETTING).ok();
    assert_eq!(resolve_origin(set.as_deref(), &files, trust.as_deref()).unwrap(), API_ORIGIN);
    let grants = PushBot::default().grants().to_string();
    assert_eq!(grants.lines().next(), Some(format!("net.fetch {API_ORIGIN}").as_str()));
    let net = format!("net.fetch {API_ORIGIN}");
    let short = if SHORT_ORIGIN.is_empty() {
        net.clone()
    } else {
        format!("net.fetch {SHORT_ORIGIN}")
    };
    assert_eq!(
        grants.lines().collect::<Vec<_>>(),
        [
            net.as_str(),
            short.as_str(),
            "net.fetch https://exp.host",
            "net.fetch https://itunes.apple.com",
            "auth.session https://accounts.google.com",
            "auth.session https://github.com",
            "auth.session https://api.notion.com",
            "auth.callback push://auth/callback",
            "auth.callback push://integrations/github/callback",
            "auth.callback push://integrations/google/callback",
            "auth.callback push://integrations/notion/callback",
            "auth.callback push://integrations/drive/callback",
            "auth.apple app.push.bot",
            "device.notifications purpose.notifications",
            "device.push",
            "device.local-auth purpose.vault",
            "secret.keep session",
            "secret.keep admitted",
            "secret.keep invite",
            "secret.keep push-token",
            "secret.keep notice",
            "secret.keep transfer-notice",
            "secret.keep legal",
            "secret.keep terms-seen",
            "fs.read app:/data/list-cache",
            "fs.write app:/data/list-cache",
            "fs.read app:/data/diagnostics",
            "fs.write app:/data/diagnostics",
            "fs.read app:/data/crash",
            "fs.write app:/data/crash",
            "fs.read app:/data/drafts",
            "fs.write app:/data/drafts",
            "fs.read app:/tmp/picked",
            "fs.write app:/tmp/picked",
            "fs.read app:/cache/share",
            "fs.write app:/cache/share",
            "fs.read app:/cache/preview",
            "fs.write app:/cache/preview",
            "clipboard.read",
        ]
    );
}

#[test]
fn every_integration_callback_has_an_auth_callback_grant() {
    let grants = PushBot::default().grants().to_string();
    let callbacks = [
        crate::features::github::GITHUB_CALLBACK,
        crate::features::my::GOOGLE_REDIRECT_URI,
        crate::features::my::NOTION_CALLBACK,
        crate::features::my::DRIVE_CALLBACK,
    ];
    for callback in callbacks {
        let grant = format!("auth.callback {callback}");
        assert!(grants.lines().any(|line| line == grant), "missing grant: {grant}");
    }
}

#[test]
fn face_id_purpose_names_the_saved_login_it_unlocks() {
    let ko: serde_json::Value = serde_json::from_str(include_str!("../../strings/ko.json")).unwrap();
    let en: serde_json::Value = serde_json::from_str(include_str!("../../strings/en.json")).unwrap();
    assert_eq!(ko["purpose.vault"], "Bot이 저장한 로그인 정보를 쓰기 전에 Face ID로 본인인지 확인해요.");
    assert_eq!(en["purpose.vault"], "Face ID checks it's you before Bot uses a saved login.");
}

#[test]
fn the_english_table_has_every_korean_key() {
    let ko: serde_json::Value = serde_json::from_str(include_str!("../../strings/ko.json")).unwrap();
    let en: serde_json::Value = serde_json::from_str(include_str!("../../strings/en.json")).unwrap();
    let missing: Vec<&str> = ko
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .filter(|key| en.get(*key).is_none())
        .collect();
    assert!(missing.is_empty(), "English is missing: {missing:?}");
}

#[test]
fn the_english_table_holds_no_korean() {
    let en: serde_json::Value = serde_json::from_str(include_str!("../../strings/en.json")).unwrap();
    let korean: Vec<&str> = en
        .as_object()
        .unwrap()
        .iter()
        .filter(|(_, text)| text.as_str().unwrap_or_default().chars().any(is_hangul))
        .map(|(key, _)| key.as_str())
        .collect();
    assert!(korean.is_empty(), "Korean in the English table: {korean:?}");
}

#[test]
fn every_api_request_carries_the_client_version() {
    let mut app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
    app.set_client_version("1.10.0");
    let chat = crate::features::chat::stream_request(&app, "bots/b1/messages/stream", vec![], None, Some("t"), 0.0);
    assert_eq!(header(&chat, "X-Client-Version"), Some("1.10.0"));
    assert_eq!(header(&chat, "X-Client-App"), Some("push-bot"));
}

#[test]
fn api_requests_carry_the_app_language_after_it_is_set() {
    let mut app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
    app.set_language("en");
    let chat = crate::features::chat::stream_request(&app, "bots/b1/messages/stream", vec![], None, Some("t"), 0.0);
    assert_eq!(header(&chat, "Accept-Language"), Some("en"));
    let mut get = Exchange::new(Method::Get, "me", Options::default(), || "key".into());
    let request = get.send_with_context(&app.auth.base, Some("t"), &app.version, &app.language, &app.time_zone);
    assert_eq!(header(&request, "Accept-Language"), Some("en"));
}

#[test]
fn api_requests_default_to_english_before_a_language_is_set() {
    let app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
    assert_eq!(app.language, "en");
    let chat = crate::features::chat::stream_request(&app, "bots/b1/messages/stream", vec![], None, Some("t"), 0.0);
    assert_eq!(header(&chat, "Accept-Language"), Some("en"));
    let mut get = Exchange::new(Method::Get, "me", Options::default(), || "key".into());
    let request = get.send_with_context(&app.auth.base, Some("t"), &app.version, &app.language, &app.time_zone);
    assert_eq!(header(&request, "Accept-Language"), Some("en"));
}

#[test]
fn api_requests_carry_the_time_zone_only_after_it_is_set() {
    let mut app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
    let mut get = Exchange::new(Method::Get, "me", Options::default(), || "key".into());
    let before = get.send_with_context(&app.auth.base, Some("t"), &app.version, &app.language, &app.time_zone);
    assert_eq!(header(&before, "X-Time-Zone"), None);
    app.set_time_zone("America/New_York");
    let after = get.send_with_context(&app.auth.base, Some("t"), &app.version, &app.language, &app.time_zone);
    assert_eq!(header(&after, "X-Time-Zone"), Some("America/New_York"));
}

#[test]
fn a_chat_stream_carries_the_time_zone_only_after_it_is_set() {
    let mut app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
    let before = crate::features::chat::stream_request(&app, "bots/b1/messages/stream", vec![], None, Some("t"), 0.0);
    assert_eq!(header(&before, "X-Time-Zone"), None);
    app.set_time_zone("America/New_York");
    let after = crate::features::chat::stream_request(&app, "bots/b1/messages/stream", vec![], None, Some("t"), 0.0);
    assert_eq!(header(&after, "X-Time-Zone"), Some("America/New_York"));
}

#[test]
fn only_a_korean_tag_selects_korean() {
    let mut app = App::new("https://api.test/api/v1", |_| "key".into(), Default::default());
    for tag in ["ko-KR", "KO"] {
        app.set_language(tag);
        assert_eq!(app.language, "ko", "{tag}");
    }
    for tag in ["en-US", "ja-JP", "es", ""] {
        app.set_language(tag);
        assert_eq!(app.language, "en", "{tag}");
    }
}

#[test]
fn update_gate_applies_a_locale_and_leaves_the_language_when_it_is_absent() {
    let mut bot = PushBot::default();
    let mut store = crate::shared::testing::store(&[]);
    bot.answer_for(
        Target::Resource(0),
        &mut store,
        "updateGate",
        &[Value::str("2.0.0"), Value::str("1.0.0"), Value::str("ko-KR")],
    )
    .unwrap();
    assert_eq!(bot.0.app.language, "ko");
    bot.answer_for(
        Target::Resource(0),
        &mut store,
        "updateGate",
        &[Value::str("2.0.0"), Value::str("1.0.0"), Value::str("ja-JP")],
    )
    .unwrap();
    assert_eq!(bot.0.app.language, "en");
    bot.0.app.set_language("ko");
    bot.answer_for(Target::Resource(0), &mut store, "updateGate", &[Value::str("2.0.0"), Value::str("1.0.0")])
        .unwrap();
    assert_eq!(bot.0.app.language, "ko");
}

#[test]
fn the_update_gate_uses_the_stored_minimum_until_the_server_answers() {
    let mut bot = PushBot::default();
    let mut store = crate::shared::testing::store(&[]);
    let mut answer = |bot: &mut PushBot, args: &[Value]| match bot.answer_for(Target::Resource(0), &mut store, "updateGate", args) {
        Ok(Answer::Now(value)) => value,
        other => panic!("expected a synchronous gate, got {other:?}"),
    };
    let args = [Value::str("2.0.0"), Value::str("1.0.0")];
    assert_eq!(
        answer(&mut bot, &args),
        shapes::ContractValue::to_value(&shapes::UpdateGate {
            min_version: "2.0.0".into(),
            known: false,
            required: true,
        })
    );
    assert_eq!(
        answer(&mut bot, &[Value::str("1.0.0"), Value::str("1.0.0")]),
        shapes::ContractValue::to_value(&shapes::UpdateGate {
            min_version: "1.0.0".into(),
            known: false,
            required: false,
        })
    );
}

#[test]
fn a_403_required_from_an_api_call_updates_the_legal_gate_source() {
    use exact_runner::{Outcome, Response};
    let mut bot = PushBot::default();
    let mut store = crate::shared::testing::store(&[(
        "session",
        &serde_json::json!({"accessToken":"a","refreshToken":"r","accessExpiresAt": 9_000_000.0}).to_string(),
    )]);
    store.set_epoch_at_zero(1_000_000.0);
    let request = match bot.answer_for(Target::Resource(0), &mut store, "meProfile", &[]) {
        Ok(Answer::Later(request)) => request,
        other => panic!("expected the bots request, got {other:?}"),
    };
    let response = Response {
        status: 403,
        headers: vec![],
        body: serde_json::json!({"error":{"code":"CONSENT_REQUIRED","message":"consent"}})
            .to_string()
            .into_bytes(),
    };
    let _ = bot.parse_fetch_for(Target::Resource(0), request.fetch, &mut store, "bots", &[], Outcome::Response(response));
    let gate = match bot.answer_for(Target::Resource(1), &mut store, "legalGate", &[]) {
        Ok(Answer::Now(value)) => value,
        other => panic!("expected the gate, got {other:?}"),
    };
    assert_eq!(
        gate,
        shapes::ContractValue::to_value(&shapes::LegalGate {
            consent_required: true,
            terms_required: false,
            transfer_update_required: false,
            revision: 1.0,
        })
    );
}

#[test]
fn the_legal_version_the_terms_are_signed_under_is_the_one_every_shipped_document_names() {
    let named: std::collections::BTreeSet<String> = crate::features::terms::documents()
        .iter()
        .map(|d| {
            d.effective
                .split("버전")
                .nth(1)
                .and_then(|v| v.split_whitespace().next())
                .unwrap_or("none")
                .to_string()
        })
        .collect();
    assert_eq!(named.into_iter().collect::<Vec<_>>(), [crate::shared::utils::constants::LEGAL_VERSION]);
}

#[test]
fn a_426_from_an_api_call_updates_the_gate_source() {
    use exact_runner::{Outcome, Response};
    let mut bot = PushBot::default();
    let mut store = crate::shared::testing::store(&[(
        "session",
        &serde_json::json!({"accessToken":"a","refreshToken":"r","accessExpiresAt": 9_000_000.0}).to_string(),
    )]);
    store.set_epoch_at_zero(1_000_000.0);
    let request = match bot.answer_for(Target::Resource(0), &mut store, "bots", &[]) {
        Ok(Answer::Later(request)) => request,
        other => panic!("expected the bots request, got {other:?}"),
    };
    let response = Response {
        status: 426,
        headers: vec![],
        body: serde_json::json!({"error":{"code":"UPGRADE_REQUIRED","details":{"minVersion":"2.0.0"}}})
            .to_string()
            .into_bytes(),
    };
    let _ = bot.parse_fetch_for(Target::Resource(0), request.fetch, &mut store, "bots", &[], Outcome::Response(response));
    let gate = match bot.answer_for(Target::Resource(1), &mut store, "updateGate", &[Value::str(""), Value::str("1.0.0")]) {
        Ok(Answer::Now(value)) => value,
        other => panic!("expected the gate, got {other:?}"),
    };
    assert_eq!(
        gate,
        shapes::ContractValue::to_value(&shapes::UpdateGate {
            min_version: "2.0.0".into(),
            known: true,
            required: true,
        })
    );
}

const KOREAN_EXEMPTIONS: &[(&str, &str)] = &[
    ("src/features/a2ui/constants.rs:에 바로 지원하기", "server A2UI label suffix parsing"),
    ("src/features/a2ui/constants.rs: 공고에서 지원하기", "server A2UI label suffix parsing"),
    ("src/features/chat/components/vault.contract:여권", "server secret kind detection"),
    ("src/features/chat/utils/header.rs:봇", "bot name suffix comparison"),
    ("src/features/chat/utils/quick_start_items.rs:이력서", "app-assigned default document name"),
    ("src/features/chat/utils/quick_start_start.rs:을", "Korean object particle"),
    ("src/features/chat/utils/review.rs:UNITS", "number unit parsing"),
    ("src/features/chat/utils/review.rs:현재", "current date parsing"),
    ("src/features/chat/utils/thread.rs:생각", "stored thinking status comparison"),
    ("src/features/chat/utils/thread.rs:누를 버튼", "server tool card row comparison"),
    ("src/features/chat/utils/thread.rs:되돌릴 수 없어요", "server tool card row comparison"),
    ("src/features/chat/utils/thread.rs:사이트", "server tool card row comparison"),
    ("src/features/materials/constants.rs:소개", "document section alias parsing"),
    ("src/features/materials/constants.rs:경력", "document section alias parsing"),
    ("src/features/materials/constants.rs:프로젝트", "document section alias parsing"),
    ("src/features/materials/constants.rs:기술", "document section alias parsing"),
    ("src/features/materials/constants.rs:한 줄", "document section alias parsing"),
    ("src/features/my/components/legal.contract:사업자 정보", "legal business heading"),
    ("src/features/my/utils/settings.rs:상호", "legal business line"),
    ("src/features/my/utils/settings.rs:대표자", "legal business line"),
    ("src/features/my/utils/settings.rs:사업자등록번호", "legal business line"),
    ("src/features/my/utils/settings.rs:통신판매업", "legal business line"),
    ("src/features/my/utils/settings.rs:주소", "legal business line"),
    ("src/features/my/utils/settings.rs:대표전화", "legal business line"),
    ("src/features/my/utils/settings.rs:이메일", "legal business line"),
    ("src/features/my/utils/settings.rs:호스팅서비스", "legal business line"),
    ("src/features/terms/documents.json", "legal body"),
    ("src/features/terms/licenses.json", "license body"),
    ("src/features/terms/operator.json", "legal operator body"),
    ("src/features/terms/utils/blocks.rs", "legal document parsing"),
    ("src/features/terms/utils/documents.rs", "legal document parsing"),
    ("src/features/terms/utils/subtitle.rs:운영자", "legal operator line"),
    ("src/features/terms/utils/table.rs", "legal document parsing"),
    ("src/features/vault/utils/copy.rs:을/를", "Korean object particle"),
    ("src/features/vault/utils/refusal.rs", "sensitive-info keyword parsing"),
    ("src/shared/utils/sensitive/american.rs", "it reads what people write"),
    ("src/shared/utils/sensitive/american/shapes.rs", "it reads what people write"),
    ("src/shared/components/text.contract:isHangul", "Hangul range check"),
    ("src/shared/components/text.contract:continues", "Hangul range check"),
    ("src/shared/infra/mock/account.rs", "mock data"),
    ("src/shared/infra/mock/bots.rs", "mock data"),
    ("src/shared/infra/mock/cards.rs", "mock data"),
    ("src/shared/infra/mock/code.rs", "mock data"),
    ("src/shared/infra/mock/materials.rs", "mock data"),
    ("src/shared/infra/mock/stream.rs", "mock data"),
    ("src/shared/infra/mock/transcript.rs", "mock data"),
    ("src/shared/infra/mock/vault.rs", "mock data"),
    ("src/shared/utils/evidence.rs", "server evidence parsing"),
    ("src/shared/utils/hangul/constants.rs", "Hangul range constants"),
    ("src/shared/utils/hangul/particle.rs", "Korean particle handling"),
    ("src/shared/utils/names.rs", "name parsing"),
    ("src/shared/utils/sensitive/link.rs", "number kind words"),
    ("src/shared/utils/sensitive/numbers.rs", "number context words"),
    ("src/shared/utils/sensitive/words.rs", "number context words"),
    ("src/shared/utils/text.rs", "text parsing"),
];

fn is_hangul(c: char) -> bool {
    ('가'..='힣').contains(&c) || ('\u{1100}'..='\u{11FF}').contains(&c) || ('\u{3130}'..='\u{318F}').contains(&c)
}

fn kept_source(name: &str) -> bool {
    if name == "tests.rs" || name.ends_with("_tests.rs") || name.ends_with("_test.rs") || name.ends_with(".test.contract") {
        return false;
    }
    name.ends_with(".rs") || name.ends_with(".contract") || name.ends_with(".swift")
}

fn source_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if path.is_dir() {
            if name != "tests" && name != "fixtures" {
                source_files(&path, out);
            }
        } else if kept_source(&name) {
            out.push(path);
        }
    }
}

fn rust_before_tests(text: &str) -> &str {
    let marker = "#[cfg(test)]\nmod ";
    let mut rest = text;
    let mut base = 0;
    while let Some(at) = rest.find(marker) {
        let after = &rest[at + marker.len()..];
        let name_len = after.bytes().take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_').count();
        if name_len > 0 && after[name_len..].starts_with(" {") {
            return &text[..base + at];
        }
        let next = at + marker.len();
        base += next;
        rest = &rest[next..];
    }
    text
}

fn string_literals(line: &str) -> Vec<String> {
    let bytes = line.as_bytes();
    let mut found = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] != b'"' {
            i += 1;
            continue;
        }
        let start = i + 1;
        let mut end = start;
        while end < bytes.len() {
            if bytes[end] == b'\\' {
                end += 2;
                continue;
            }
            if bytes[end] == b'"' {
                break;
            }
            end += 1;
        }
        if end <= bytes.len() {
            let literal = &line[start..end.min(line.len())];
            if literal.chars().any(is_hangul) {
                found.push(literal.to_string());
            }
        }
        i = end + 1;
    }
    found
}

fn korean_is_exempt(path: &str, line: &str) -> bool {
    KOREAN_EXEMPTIONS.iter().any(|(target, _)| {
        let (file, pattern) = target.split_once(':').unwrap_or((target, ""));
        path == file && (pattern.is_empty() || line.contains(pattern))
    })
}

#[test]
fn korean_strings_live_in_the_catalog_or_an_exempt_parser() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.parent().unwrap();
    let mut files = Vec::new();
    source_files(manifest, &mut files);
    for name in ["app.contract", "app.json"] {
        let path = root.join(name);
        if path.is_file() {
            files.push(path);
        }
    }
    source_files(&root.join("modules"), &mut files);
    let mut violations = Vec::new();
    for path in files {
        let name = path
            .strip_prefix(manifest)
            .map(|relative| format!("src/{}", relative.display()))
            .unwrap_or_else(|_| path.strip_prefix(root).unwrap_or(&path).display().to_string());
        let text = std::fs::read_to_string(&path).unwrap();
        let text = if path.extension().is_some_and(|ext| ext == "rs") {
            rust_before_tests(&text)
        } else {
            &text
        };
        for (index, line) in text.lines().enumerate() {
            for literal in string_literals(line) {
                if !korean_is_exempt(&name, line) {
                    violations.push(format!("{}:{}: \"{}\"", name, index + 1, literal));
                }
            }
        }
    }
    assert!(violations.is_empty(), "Korean outside the catalog:\n{}", violations.join("\n"));
}

#[test]
fn every_file_the_scan_reader_answers_with_lies_below_a_granted_read_path() {
    let grants = PushBot::default().grants().to_string();
    let readable: Vec<&str> = grants.lines().filter_map(|line| line.strip_prefix("fs.read ")).collect();
    let swift = concat!(
        include_str!("../../modules/apple/ScanReader.swift"),
        include_str!("../../modules/apple/ScanReaderCore.swift")
    );
    let answered: Vec<&str> = swift
        .split("Path = \"")
        .chain(swift.split("path = \""))
        .filter_map(|rest| rest.split_once("\\(UUID").map(|(start, _)| start))
        .filter(|start| start.starts_with("app:/") && !start.contains('"'))
        .collect();
    assert!(answered.iter().any(|path| path.ends_with("/upload-")), "{answered:?}");
    for path in answered {
        assert!(readable.iter().any(|root| path.starts_with(&format!("{root}/"))), "{path}");
    }
}

struct Watcher {
    handle: Arc<Mutex<Changed>>,
    reads: Arc<Mutex<usize>>,
}

impl DataSource for Watcher {
    fn query(&mut self, source: &str, _: &[Value]) -> Result<Value, DataError> {
        Err(DataError::UnknownSource(source.into()))
    }

    fn changes(&mut self, changed: Changed) {
        *self.handle.lock().unwrap() = changed;
    }

    fn answer(&mut self, store: &mut Store, _: &str, _: &[Value]) -> Result<Answer, DataError> {
        store.observe_topic(ZONE_TOPIC);
        *self.reads.lock().unwrap() += 1;
        Ok(Answer::Now(Value::record(vec![Value::str("")])))
    }
}

fn watched_bot() -> (PushBot, Runner<Watcher>, Arc<Mutex<usize>>) {
    let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/time/app.contract");
    let plan = contract::compile_path(&file).expect("the fixture compiles");
    let (handle, reads) = (Arc::new(Mutex::new(Changed::noop())), Arc::new(Mutex::new(0)));
    let watcher = Watcher {
        handle: handle.clone(),
        reads: reads.clone(),
    };
    let mut runner = Runner::boot(plan, watcher, Kernel::with_monospace(), Default::default(), "/").expect("the fixture boots");
    runner.listen(Arc::new(|| {}));
    let mut bot = PushBot::default();
    bot.changes(handle.lock().unwrap().clone());
    (bot, runner, reads)
}

#[test]
fn a_new_time_zone_is_announced_on_the_handle_the_runner_gives() {
    let (mut bot, mut runner, reads) = watched_bot();
    let mut store = crate::shared::testing::store(&[]);
    bot.answer_for(Target::Mutation(0), &mut store, "setTimeOffset", &[Value::Number(-300.0)])
        .unwrap();
    assert!(runner.has_announced());
    assert!(runner.apply_announced().1.is_none());
    assert_eq!(*reads.lock().unwrap(), 2);
}

#[test]
fn a_reply_that_leaves_the_legal_and_update_gates_as_they_were_announces_nothing() {
    let (mut bot, mut runner, _) = watched_bot();
    let mut store = crate::shared::testing::store(&[(
        "session",
        &serde_json::json!({"accessToken":"a","refreshToken":"r","accessExpiresAt": 9_000_000.0}).to_string(),
    )]);
    store.set_epoch_at_zero(1_000_000.0);
    let mut answered = |bot: &mut PushBot| {
        let request = match bot.answer_for(Target::Resource(0), &mut store, "bots", &[]) {
            Ok(Answer::Later(request)) => request,
            other => panic!("expected the bots request, got {other:?}"),
        };
        let outcome = reply(200, serde_json::json!({"data": []}));
        let _ = bot.parse_fetch_for(Target::Resource(0), request.fetch, &mut store, "bots", &[], outcome);
    };
    answered(&mut bot);
    assert!(runner.has_announced());
    assert!(runner.apply_announced().1.is_none());
    answered(&mut bot);
    assert!(!runner.has_announced());
}
